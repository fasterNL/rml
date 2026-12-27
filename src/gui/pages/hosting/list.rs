//! The list of your own servers, of the directories that could become one, and of
//! those in the games' multiplayer lists.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iced::widget::{column, container, row, space};
use iced::{Center, Fill, Task};
use rmlib::extra::instances::Instances;
use rmlib::extra::server::{
    EULA_URL, Properties, ServerConfig, ServerState, Servers as Store, guess_version,
};

use super::{Control, Pending, Row, background, controls, note, read_row, report, servers};
use crate::gui::effect::{Do, Effect};
use crate::gui::games::Spec;
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::pages::{Env, Header, Page};
use crate::gui::route::{Route, ServerTab};
use crate::gui::strings::{self, hosting as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::{link, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::{list, section, section_with_field};
use crate::gui::widgets::dialog::Dialog;
use crate::gui::widgets::feedback;
use crate::gui::widgets::input::{self, check, labelled, search, select};
use crate::gui::widgets::path::{self, Act};
use crate::gui::widgets::{Element, picture, slot};
use crate::shared::content::{self, ContentKind};
use crate::shared::images::Source;
use crate::shared::library::{self, TargetKind};
use crate::shared::text::sanitize;
use crate::shared::{Outcome, error};

/// An entry of the multiplayer list of an instance.
#[derive(Clone, Debug)]
pub struct Joined {
    instance: String,
    name: String,
    address: String,
    hidden: bool,
}

fn joined(instances: &Instances) -> Vec<Joined> {
    let targets = library::rows(instances, Vec::new(), true).unwrap_or_default();
    let mut all = Vec::new();
    for row in targets {
        let target = row.target;
        if target.kind != TargetKind::Instance {
            continue;
        }
        let rows = content::rows(&target, ContentKind::Servers).unwrap_or_default();
        all.extend(rows.into_iter().filter_map(|entry| {
            let server = entry.server?;
            Some(Joined {
                instance: target.name.clone(),
                name: sanitize(&server.name),
                address: server.address,
                hidden: !entry.enabled,
            })
        }));
    }
    all
}

fn read(servers: &rmlib::extra::server::Servers, known: &[Arc<Row>]) -> Outcome<Vec<Arc<Row>>> {
    let names = servers.names().map_err(crate::shared::error)?;
    let rows = names.iter().map(|name| {
        let known = known.iter().find(|r| &r.name == name);
        Arc::new(read_row(servers, name, known.map(Arc::as_ref)))
    });
    Ok(rows.collect())
}

/// A directory with a jar that is no server yet.
#[derive(Clone, Debug)]
pub struct Unset {
    /// As its folder is named: safe by the rules of `rmlib`.
    name: String,
    dir: PathBuf,
    /// As the files are named; `sanitize` them to show them.
    jars: Vec<String>,
    version: Option<String>,
    /// Its eula.txt says yes already.
    eula: bool,
}

fn read_unset(servers: &Store) -> Outcome<Vec<Arc<Unset>>> {
    let found = servers.found().map_err(error)?;
    let all = found.into_iter().map(|found| {
        let eula = Properties::read(&found.dir.join("eula.txt")).is_ok_and(|eula| {
            eula.get("eula")
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
        });
        Arc::new(Unset {
            name: found.name,
            dir: found.dir,
            jars: found.jars,
            version: found.version.map(|v| sanitize(&v)),
            eula,
        })
    });
    Ok(all.collect())
}

/// What the dialog that sets up a directory holds.
struct Setup {
    found: Arc<Unset>,
    version: String,
    /// The user typed the version: another jar does not change it.
    typed: bool,
    /// Empty until one of several is chosen.
    jar: String,
    eula: bool,
    wrong: Option<&'static str>,
}

/// Adopts the directory and installs what is missing. It is the user's: whatever
/// fails, it stays.
fn setup_job(env: &Env, found: Arc<Unset>, version: String, jar: String) -> Job {
    let servers = servers(env);
    let title = words::setting_up(&sanitize(&found.name));
    Job::online(title, Changed::Servers, move |progress| async move {
        let servers = servers()?;
        let config = ServerConfig::new(version);
        let server = servers.adopt(&found.name, &config, &jar).map_err(error)?;
        let name = sanitize(&server.name);
        let installed = async {
            if !found.eula {
                server.accept_eula()?;
            }
            let told = progress.clone();
            servers
                .install(&server.name, move |event| report(&told, event))
                .await
        };
        installed
            .await
            .map_err(|e| words::not_ready(&name, &error(e)))?;
        Ok(words::created(&name))
    })
    .whole()
}

#[derive(Default)]
pub struct Servers {
    /// The directories that could be set up; not looked for on every tick.
    unset: Vec<Arc<Unset>>,
    unset_error: Option<String>,
    looked: u64,
    setup: Option<Setup>,
    rows: Option<Vec<Arc<Row>>>,
    error: Option<String>,
    joined: Vec<Joined>,
    filter: String,
    pending: Pending,
    /// How often the list was asked for: only the last answer counts.
    asked: u64,
    /// A question is out, so the next tick asks none.
    reading: bool,
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, Outcome<Vec<Arc<Row>>>),
    Joined(Vec<Joined>),
    Reload,
    Filter(String),
    Open(String, ServerTab),
    New,
    Control(Control),
    Play(String, String),
    Path(Act),
    Found(u64, Outcome<Vec<Arc<Unset>>>),
    SetUp(String),
    Version(String),
    Jar(String),
    /// The version a jar of the directory seems to be of.
    Guessed(String, Option<String>),
    Eula(bool),
    CopyEula,
    Confirm,
    Cancel,
}

impl Servers {
    fn load(&mut self, env: &Env) -> Effect<Message> {
        self.asked += 1;
        self.reading = true;
        let (asked, servers) = (self.asked, servers(env));
        let known = self.rows.clone().unwrap_or_default();
        Do::Run(Task::future(async move {
            let rows = background(move || read(&servers()?, &known)).await;
            Message::Loaded(asked, rows)
        }))
        .into()
    }

    /// Looks for directories to set up: this opens their jars.
    fn look(&mut self, env: &Env) -> Effect<Message> {
        self.looked += 1;
        let (asked, servers) = (self.looked, servers(env));
        Do::Run(Task::future(async move {
            let found = background(move || read_unset(&servers()?)).await;
            Message::Found(asked, found)
        }))
        .into()
    }

    fn unset<'a>(&'a self, env: &'a Env) -> Option<Element<'a, Message>> {
        let ui = &env.ui;
        // One that is being set up is among the servers already
        let known = |name: &str| self.rows.iter().flatten().any(|r| r.name == name);
        let shown: Vec<&Arc<Unset>> = self.unset.iter().filter(|u| !known(&u.name)).collect();
        if shown.is_empty() && self.unset_error.is_none() {
            return None;
        }
        let failed = self.unset_error.as_ref().map(|e| {
            let text = format!("{}: {e}", words::unreadable());
            note(ui, Icon::Error, ui.c.error.text, text)
        });
        let count = shown.len();
        let rows = shown.into_iter().map(|found| {
            let jars: Vec<String> = found.jars.iter().map(|j| sanitize(j)).collect();
            let mut about = jars.join(", ");
            if let Some(version) = &found.version {
                about = format!("{about} · {}", strings::minecraft(version));
            }
            let text = column![
                clamp(ui, sanitize(&found.name), 1),
                clamp(ui, about, 1).size(ui.sm()).color(ui.c.text_muted)
            ]
            .width(Fill);
            let set_up = text_button(ui, words::set_up())
                .icon(Icon::Plus)
                .small()
                .on_press(Message::SetUp(found.name.clone()));
            let folder = path::small(ui, Act::Open(found.dir.clone()), Message::Path);
            row![text, set_up, folder]
                .spacing(12)
                .padding([8, 0])
                .align_y(Center)
                .into()
        });
        let body = column![failed, list(ui, rows)].spacing(6);
        Some(section(ui, words::not_set_up(), Some(count), None, body))
    }

    fn pictures(&self) -> Effect<Message> {
        let rows = self.rows.iter().flatten();
        let pictures = rows.filter_map(|row| row.icon.clone());
        Effect(pictures.map(|p| Do::Image(Source::File(p))).collect())
    }

    fn row<'a>(&'a self, env: &'a Env, server: &'a Arc<Row>) -> Element<'a, Message> {
        let ui = &env.ui;
        let own = server
            .icon
            .clone()
            .and_then(|p| env.images.get(&Source::File(p)));
        let lead = slot(
            ui,
            48.0,
            picture(own.unwrap_or_else(|| block("server")), 48.0),
        );
        let name = link(
            ui,
            server.name.as_str(),
            ui.md(),
            ui.c.title,
            Message::Open(server.name.clone(), ServerTab::Console),
        );
        if let Some(broken) = &server.broken {
            let words = column![name, note(ui, Icon::Error, ui.c.error.text, broken.clone())];
            return row![lead, words.spacing(4)]
                .spacing(12)
                .padding([10, 0])
                .align_y(Center)
                .into();
        }
        let about = column![name, ui.small(server.runs()).color(ui.c.text_muted)]
            .spacing(2)
            .width(Fill);
        let players = if server.state == ServerState::Running {
            words::online(server.players.len(), &server.max_players)
        } else {
            strings::nothing().into()
        };
        let address = server.lan.first().map(|r| r.address.clone());
        let address = address.unwrap_or_else(|| server.join_address());
        let wide = ui.page_width() >= 720.0;
        let buttons = controls(ui, server, self.pending.of(&server.name), Message::Control);
        let open = text_button(ui, words::open())
            .ghost()
            .on_press(Message::Open(server.name.clone(), ServerTab::Console));
        let buttons = row(buttons)
            .push(open)
            .push(path::small(
                ui,
                Act::Open(server.dir.clone()),
                Message::Path,
            ))
            .spacing(8)
            .align_y(Center);
        let state = container(server.state(ui)).width(96);
        let top: Element<_> = if wide {
            row![
                lead,
                about,
                state,
                container(ui.small(players)).width(100),
                container(clamp(ui, address, 1).size(ui.sm())).width(150),
                container(buttons).align_right(240),
            ]
            .spacing(12)
            .align_y(Center)
            .into()
        } else {
            column![
                row![lead, about, state].spacing(12).align_y(Center),
                row![
                    ui.small(players),
                    ui.small(address),
                    space().width(Fill),
                    buttons
                ]
                .spacing(12)
                .align_y(Center)
            ]
            .spacing(8)
            .into()
        };
        let crash = server
            .crash
            .as_ref()
            .map(|(why, fix)| note(ui, Icon::Crash, ui.c.error.text, format!("{why} {fix}")));
        let exit = (server.state == ServerState::Crashed && server.crash.is_none())
            .then(|| server.exit.as_deref())
            .flatten()
            .map(|exit| note(ui, Icon::Crash, ui.c.error.text, words::exit(exit)));
        let orphan = (server.state == ServerState::Orphaned).then(|| {
            note(
                ui,
                Icon::Warning,
                ui.c.error.text,
                words::orphan_text().into(),
            )
        });
        let open_to_all = server.open.then(|| {
            note(
                ui,
                Icon::Warning,
                ui.c.warning.text,
                words::open_warning().into(),
            )
        });
        column![top, crash, exit, orphan, open_to_all]
            .spacing(6)
            .padding([10, 0])
            .into()
    }

    fn joined<'a>(&'a self, env: &'a Env) -> Option<Element<'a, Message>> {
        let ui = &env.ui;
        if self.joined.is_empty() {
            return None;
        }
        let rows = self.joined.iter().map(|entry| {
            let hidden = if entry.hidden {
                format!(" · {}", words::hidden_entry())
            } else {
                String::new()
            };
            let about = words::join_from(&entry.instance, &sanitize(&entry.address));
            let about = format!("{about}{hidden}");
            let text = column![
                clamp(ui, entry.name.as_str(), 1),
                clamp(ui, about, 1).size(ui.sm()).color(ui.c.text_muted)
            ]
            .width(Fill);
            let join = text_button(ui, words::join())
                .icon(Icon::Play)
                .small()
                .on_press(Message::Play(entry.instance.clone(), entry.address.clone()));
            row![text, join]
                .spacing(12)
                .padding([8, 0])
                .align_y(Center)
                .into()
        });
        let head = column![
            ui.small(words::joined_text()).color(ui.c.text_quiet),
            list(ui, rows)
        ]
        .spacing(6);
        Some(section(ui, words::joined(), None, None, head))
    }
}

#[cfg(test)]
impl Servers {
    pub fn unset_names(&self) -> Vec<String> {
        self.unset.iter().map(|u| u.name.clone()).collect()
    }
}

impl Page for Servers {
    type Message = Message;

    fn open(&mut self, _: &Route, env: &Env) -> Effect<Message> {
        let instances = env.instances();
        let others = Do::Run(Task::future(async move {
            let read = background(move || Ok(joined(&instances()?))).await;
            Message::Joined(read.unwrap_or_default())
        }));
        self.load(env).and_all(self.look(env)).and(others)
    }

    fn close(&mut self) {
        self.setup = None;
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Path(act) => return act.effect(),
            Message::Loaded(asked, _) if asked != self.asked => {}
            Message::Loaded(_, Ok(rows)) => {
                let new = self.rows.as_ref().is_none_or(|old| {
                    old.len() != rows.len() || old.iter().zip(&rows).any(|(a, b)| a.icon != b.icon)
                });
                (self.rows, self.error, self.reading) = (Some(rows), None, false);
                if new {
                    return self.pictures();
                }
            }
            Message::Loaded(_, Err(e)) => {
                (self.rows, self.error, self.reading) = (None, Some(e), false);
            }
            Message::Joined(joined) => self.joined = joined,
            Message::Reload => {
                self.error = None;
                return self.load(env).and_all(self.look(env));
            }
            Message::Filter(text) => self.filter = text,
            Message::Open(name, tab) => return Do::Go(Route::Server { name, tab }).into(),
            Message::New => return Do::Go(Route::ServerNew).into(),
            Message::Control(control) => {
                let done = matches!(control, Control::Done(..));
                let effect = self.pending.update(control).map(Message::Control);
                return if done {
                    effect.and_all(self.load(env))
                } else {
                    effect
                };
            }
            Message::Play(instance, address) => {
                let spec = Spec::instance(&instance, sanitize(&address), false)
                    .with(["--server", &address]);
                return Do::Play(spec).into();
            }
            Message::Found(asked, _) if asked != self.looked => {}
            Message::Found(_, Ok(found)) => (self.unset, self.unset_error) = (found, None),
            Message::Found(_, Err(e)) => (self.unset, self.unset_error) = (Vec::new(), Some(e)),
            Message::SetUp(name) => {
                let found = self.unset.iter().find(|u| u.name == name);
                self.setup = found.map(|found| Setup {
                    found: found.clone(),
                    version: found.version.clone().unwrap_or_default(),
                    typed: false,
                    jar: match found.jars.as_slice() {
                        [only] => only.clone(),
                        _ => String::new(),
                    },
                    eula: false,
                    wrong: None,
                });
            }
            Message::Version(version) => {
                if let Some(setup) = &mut self.setup {
                    (setup.version, setup.typed, setup.wrong) = (version, true, None);
                }
            }
            Message::Jar(jar) => {
                if let Some(setup) = &mut self.setup {
                    setup.jar = jar.clone();
                    let path = setup.found.dir.join(&jar);
                    return Do::Run(Task::future(async move {
                        let found = tokio::task::spawn_blocking(move || guess_version(&path));
                        let found = found.await.ok().flatten().map(|v| sanitize(&v));
                        Message::Guessed(jar, found)
                    }))
                    .into();
                }
            }
            Message::Guessed(jar, found) => {
                if let Some(setup) = &mut self.setup
                    && setup.jar == jar
                    && !setup.typed
                {
                    let found = found.or_else(|| setup.found.version.clone());
                    setup.version = found.unwrap_or_default();
                }
            }
            Message::Eula(on) => {
                if let Some(setup) = &mut self.setup {
                    (setup.eula, setup.wrong) = (on, None);
                }
            }
            Message::CopyEula => {
                return Do::Run(iced::clipboard::write(EULA_URL.to_string())).into();
            }
            Message::Confirm => {
                let Some(setup) = &mut self.setup else {
                    return Effect::none();
                };
                if setup.jar.is_empty() {
                    return Effect::none();
                }
                let version = setup.version.trim().to_string();
                if version.is_empty() {
                    setup.wrong = Some(words::bad_version());
                } else if !setup.found.eula && !setup.eula {
                    setup.wrong = Some(words::eula_needed());
                } else {
                    let job = setup_job(env, setup.found.clone(), version, setup.jar.clone());
                    self.setup = None;
                    return Do::Start(job).into();
                }
            }
            Message::Cancel => self.setup = None,
        }
        Effect::none()
    }

    fn changed(&mut self, what: Changed, env: &Env) -> Effect<Message> {
        match what {
            Changed::Servers => self.load(env).and_all(self.look(env)),
            Changed::Library => Effect::none(),
        }
    }

    fn every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn poll(&mut self, env: &Env) -> Effect<Message> {
        if self.reading {
            Effect::none()
        } else {
            self.load(env)
        }
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let running: Vec<&str> = self
            .rows
            .iter()
            .flatten()
            .filter(|r| r.state.is_active() && r.broken.is_none())
            .map(|r| r.name.as_str())
            .collect();
        let subtitle = if running.is_empty() {
            String::new()
        } else {
            format!("{}: {}", words::running(), running.join(", "))
        };
        let new = text_button(ui, words::new())
            .icon(Icon::Plus)
            .primary()
            .on_press(Message::New);
        Header {
            subtitle,
            actions: vec![new.into()],
            ..Header::new(strings::nav_servers())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        if let Some(error) = &self.error {
            let again = text_button(ui, strings::try_again())
                .icon(Icon::Refresh)
                .on_press(Message::Reload);
            return feedback::failed(ui, words::unreadable(), error, vec![again.into()]);
        }
        let Some(rows) = &self.rows else {
            return feedback::loading_tiles(ui, 1, 6);
        };
        let own: Element<_> = if rows.is_empty() {
            let new = text_button(ui, words::new())
                .icon(Icon::Plus)
                .primary()
                .on_press(Message::New);
            feedback::empty(
                ui,
                block("server"),
                words::none(),
                words::none_text(),
                vec![new.into()],
            )
        } else {
            let filter = self.filter.to_lowercase();
            let shown = rows
                .iter()
                .filter(|r| r.name.to_lowercase().contains(&filter))
                .map(|r| self.row(env, r));
            let field = search(
                ui,
                "servers-filter",
                words::filter(),
                &self.filter,
                256.0,
                Message::Filter,
            );
            let care: Vec<Element<_>> = rows
                .iter()
                .filter(|r| matches!(r.state, ServerState::Crashed | ServerState::Orphaned))
                .map(|r| {
                    let text = match &r.crash {
                        _ if r.state == ServerState::Orphaned => words::orphan_text().to_string(),
                        Some((why, fix)) => format!("{why} {fix}"),
                        None => words::exit(r.exit.as_deref().unwrap_or(strings::nothing())),
                    };
                    let text = format!("{}: {text}", r.name);
                    let text = container(note(ui, Icon::Warning, ui.c.error.text, text));
                    let open = text_button(ui, words::open())
                        .small()
                        .on_press(Message::Open(r.name.clone(), ServerTab::Console));
                    row![text.width(Fill), open]
                        .spacing(12)
                        .align_y(Center)
                        .into()
                })
                .collect();
            let care = (!care.is_empty()).then(|| {
                let title = ui.strong(words::care()).color(ui.c.title);
                column![title, column(care).spacing(8)].spacing(8)
            });
            let content = column![
                care,
                list(ui, shown),
                note(ui, Icon::Info, ui.c.text_quiet, words::goes_on().into())
            ]
            .spacing(12);
            section_with_field(ui, words::yours(), Some(rows.len()), field, content)
        };
        column![own, self.unset(env), self.joined(env)]
            .spacing(32)
            .into()
    }

    fn dialog<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        let ui = &env.ui;
        let setup = self.setup.as_ref()?;
        let found = &setup.found;
        let jar = (found.jars.len() > 1).then(|| {
            let chosen = Some(setup.jar.clone()).filter(|j| !j.is_empty());
            let jars = select(ui, found.jars.clone(), chosen, Message::Jar);
            labelled(ui, words::server_jar(), jars, None, None)
        });
        let version = input::field(
            ui,
            "setup-version",
            "b1.7.3",
            &setup.version,
            false,
            Message::Version,
        )
        .on_submit(Message::Confirm);
        let eula = (!found.eula).then(|| {
            column![
                check(ui, words::eula(), setup.eula, Message::Eula),
                ui.small(words::eula_why()).color(ui.c.text_muted),
                text_button(ui, words::eula_link())
                    .icon(Icon::Copy)
                    .small()
                    .ghost()
                    .on_press(Message::CopyEula),
            ]
            .spacing(4)
        });
        let body = column![
            jar,
            labelled(ui, words::version(), version, None, setup.wrong),
            eula,
        ]
        .spacing(12);
        let ready = !setup.jar.is_empty();
        Some(Dialog {
            title: words::set_up_what(&sanitize(&found.name)),
            body: body.into(),
            buttons: vec![
                text_button(ui, strings::cancel())
                    .on_press(Message::Cancel)
                    .into(),
                text_button(ui, words::set_up())
                    .primary()
                    .on_press_maybe(ready.then_some(Message::Confirm))
                    .into(),
            ],
            close: Message::Cancel,
            drawer: false,
        })
    }

    fn key(&mut self, key: &iced::keyboard::Key, _: &Env) -> Effect<Message> {
        match key.as_ref() {
            iced::keyboard::Key::Character("/") => Do::Run(iced::widget::operation::focus(
                iced::widget::Id::new("servers-filter"),
            ))
            .into(),
            _ => Effect::none(),
        }
    }
}
