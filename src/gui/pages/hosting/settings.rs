//! The tab Settings: core and version, how Java is run, and server.properties.

use std::collections::BTreeMap;

use iced::widget::{column, container, row};
use iced::{Center, Fill, Task};
use rmlib::extra::server::{
    CoreBuild, Properties, ServerChange, ServerCore, Servers, core_builds, is_secret_property,
};

use super::core_text;
use super::server::{Message as Page, Open, ServerPage, form};
use super::{Row, background, report, servers};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::pages::Env;
use crate::gui::pick::{self, Ask};
use crate::gui::strings::hosting as words;
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::Element;
use crate::gui::widgets::button::{icon_button, text_button};
use crate::gui::widgets::data::{list, section};
use crate::gui::widgets::dialog::Dialog;
use crate::gui::widgets::feedback::Kind;
use crate::gui::widgets::icon_grid::{Icons, ensure, icon_grid};
use crate::gui::widgets::input::{self, check, labelled, search, select, switch};
use crate::gui::widgets::path;
use crate::shared::text::sanitize;
use crate::shared::{Outcome, error};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Ram,
    Java,
    Jvm,
    AutoRestart,
    Keep,
    /// The hours between two scheduled backups.
    Every,
    EveryKeep,
    Icon,
    Property(String),
}

/// What was typed; it may be a password, so it is never printed.
#[derive(Clone, Default, PartialEq)]
pub struct Typed(String);

#[cfg(test)]
impl From<String> for Typed {
    fn from(text: String) -> Self {
        Self(text)
    }
}

impl std::fmt::Debug for Typed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("…")
    }
}

#[derive(Debug, Default)]
pub struct Stored {
    values: BTreeMap<Key, String>,
    /// Keys of server.properties whose value was not read into the window.
    secrets: Vec<String>,
    pub(super) icons: Icons,
    version: String,
    core: ServerCore,
    build: Option<String>,
    /// The jar of a custom server, and those it could run instead.
    jar: Option<String>,
    jars: Vec<String>,
}

/// The jars at the top of the directory of a server.
fn jars(dir: &std::path::Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut jars: Vec<String> = entries
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.') && name.to_lowercase().ends_with(".jar"))
        .collect();
    jars.sort();
    jars
}

pub(super) fn read(servers: &Servers, name: &str) -> Outcome<Stored> {
    let server = servers.get(name).map_err(error)?;
    let choice = server.core().map_err(error)?;
    let config = &server.config;
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    let java = config.java.as_ref().map(|j| j.display().to_string());
    let mut values = BTreeMap::from([
        (Key::Ram, text(&config.ram)),
        (Key::Java, java.unwrap_or_default()),
        (Key::Jvm, text(&config.jvm_args)),
        (
            Key::AutoRestart,
            if config.auto_restart { "true" } else { "" }.into(),
        ),
        (
            Key::Keep,
            config
                .backup_before_start
                .map_or_else(String::new, |n| n.to_string()),
        ),
        (
            Key::Every,
            config
                .backup_every_hours
                .map_or_else(String::new, |n| n.to_string()),
        ),
        (
            Key::EveryKeep,
            config
                .backup_every_keep
                .map_or_else(String::new, |n| n.to_string()),
        ),
        (
            Key::Icon,
            servers.icon(name).ok().flatten().unwrap_or_default(),
        ),
    ]);
    let mut secrets = Vec::new();
    for (key, value) in server.properties().map_err(error)?.iter() {
        let value = if is_secret_property(key) {
            if !value.is_empty() {
                secrets.push(key.to_string());
            }
            String::new()
        } else {
            value.to_string()
        };
        values.insert(Key::Property(key.to_string()), value);
    }
    Ok(Stored {
        values,
        secrets,
        icons: Icons::read(),
        version: config.version_id.clone(),
        core: choice.core,
        build: choice.build,
        jars: choice
            .jar
            .as_ref()
            .map_or_else(Vec::new, |_| jars(&server.dir)),
        jar: choice.jar,
    })
}

#[derive(Default)]
pub struct State {
    /// Only what differs from what is stored.
    draft: BTreeMap<Key, String>,
    find: String,
    /// A line of server.properties that is not there yet.
    line: String,
    revealed: Option<(String, Typed)>,
}

impl State {
    /// Keeps what was typed, but for what is stored like that by now.
    pub(super) fn loaded(&mut self, stored: &Stored) {
        self.draft
            .retain(|key, value| stored.values.get(key) != Some(value));
    }
}

/// The core, build and version a server is to have.
#[derive(Debug)]
pub struct Change {
    version: String,
    core: ServerCore,
    /// Empty for the newest stable one.
    build: String,
    builds: Option<Outcome<Vec<CoreBuild>>>,
    downgrade: bool,
    asked: u64,
    /// The jar, if the server is custom already, and those in its directory.
    jar: Option<String>,
    jars: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Set(Key, Typed),
    BrowseJava,
    PickedJava(crate::gui::pick::Picked),
    Find(String),
    Line(String),
    AddLine,
    Default(String),
    Reveal(String),
    Revealed(String, Typed),
    Hide,
    Discard,
    Save,
    AskChange,
    Version(String),
    Core(ServerCore),
    Build(String),
    Jar(String),
    Builds(u64, Outcome<Vec<CoreBuild>>),
    Downgrade(bool),
    Change,
}

/// A core as shown in a list of choices.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct CoreName(pub ServerCore);

impl std::fmt::Display for CoreName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.title())
    }
}

fn check_draft(draft: &BTreeMap<Key, String>) -> Result<(), &'static str> {
    let port = draft.get(&Key::Property("server-port".into()));
    if port.is_some_and(|p| !p.is_empty() && !p.parse::<u16>().is_ok_and(|p| p > 0)) {
        return Err(words::bad_port());
    }
    let keep = draft.get(&Key::Keep);
    if keep.is_some_and(|k| !k.is_empty() && !k.parse::<u32>().is_ok_and(|n| n > 0)) {
        return Err(words::bad_keep());
    }
    let number = |key| {
        draft
            .get(&key)
            .map(|v: &String| v.trim())
            .filter(|v| !v.is_empty())
    };
    let hours = |v: &str| v.parse::<u32>().is_ok_and(|n| (1..=720).contains(&n));
    if number(Key::Every).is_some_and(|v| !hours(v)) {
        return Err(words::backup_every_wrong());
    }
    let count = |v: &str| v.parse::<u32>().is_ok_and(|n| n > 0);
    if number(Key::EveryKeep).is_some_and(|v| !count(v)) {
        return Err(words::backup_every_keep_wrong());
    }
    Ok(())
}

/// Writes what differs; the rest stays as it is now.
pub(super) fn store(
    servers: &Servers,
    name: &str,
    draft: &BTreeMap<Key, String>,
) -> Outcome<String> {
    let mut server = servers.get(name).map_err(error)?;
    let mut properties = server.properties().map_err(error)?;
    let defaults = Properties::new_server();
    let before = server.config.clone();
    let mut icon = None;
    for (key, value) in draft {
        let text = Some(value.clone()).filter(|v| !v.trim().is_empty());
        let config = &mut server.config;
        match key {
            Key::Ram => config.ram = text,
            Key::Java => {
                config.java = text.map(|j| crate::cli::commands::instance::java_setting(j.into()));
            }
            Key::Jvm => config.jvm_args = text,
            Key::AutoRestart => config.auto_restart = value == "true",
            Key::Keep => config.backup_before_start = value.parse().ok(),
            Key::Every => config.backup_every_hours = value.trim().parse().ok(),
            Key::EveryKeep => config.backup_every_keep = value.trim().parse().ok(),
            Key::Icon => icon = Some(text),
            Key::Property(key) if value.is_empty() => match defaults.get(key) {
                Some(default) => properties.set(key, default),
                None => {
                    properties.remove(key);
                }
            },
            Key::Property(key) => properties.set(key, value),
        }
    }
    // Refused before anything is written
    properties.port().map_err(error)?;
    server.config.check().map_err(error)?;
    if server.config != before {
        servers.save(&server).map_err(error)?;
    }
    server.save_properties(&properties).map_err(error)?;
    if let Some(icon) = icon {
        if let Some(icon) = &icon {
            // A failure shows below, as that of the icon itself
            let _ = ensure(icon);
        }
        servers.set_icon(name, icon.as_deref()).map_err(error)?;
    }
    Ok(words::saved().into())
}

impl ServerPage {
    fn builds(&mut self) -> Effect<Page> {
        let Some(Open::Change(change)) = &mut self.open else {
            return Effect::none();
        };
        change.asked += 1;
        (change.builds, change.build) = (None, String::new());
        let (asked, core) = (change.asked, change.core);
        let version = change.version.trim().to_string();
        if matches!(core, ServerCore::Vanilla | ServerCore::Custom) || version.is_empty() {
            return Effect::none();
        }
        Do::Run(Task::future(async move {
            let found = core_builds(core, &version).await.map_err(error);
            Page::Settings(Message::Builds(asked, found))
        }))
        .into()
    }

    fn change_of(&mut self) -> Option<&mut Change> {
        match &mut self.open {
            Some(Open::Change(change)) => Some(change),
            _ => None,
        }
    }

    pub(super) fn settings_update(&mut self, message: Message, env: &Env) -> Effect<Page> {
        let stored = match &self.part {
            Some(super::server::Part::Settings(stored)) => Some(stored.clone()),
            _ => None,
        };
        match message {
            Message::BrowseJava => {
                return pick::ask(env, Ask::file(words::java()), |picked| {
                    Page::Settings(Message::PickedJava(picked))
                });
            }
            Message::PickedJava(picked) => {
                return pick::then(picked, |path| {
                    self.settings_update(Message::Set(Key::Java, Typed(path)), env)
                });
            }
            Message::Set(key, Typed(value)) => {
                let same = stored.is_some_and(|s| {
                    let secret = matches!(&key, Key::Property(k) if s.secrets.contains(k));
                    // An empty field leaves a password as it is
                    (secret && value.is_empty())
                        || (!secret && s.values.get(&key).is_some_and(|v| *v == value))
                });
                if same {
                    self.settings.draft.remove(&key);
                } else {
                    self.settings.draft.insert(key, value);
                }
            }
            Message::Find(text) => self.settings.find = text,
            Message::Line(text) => self.settings.line = text,
            Message::AddLine => {
                if let Some((key, value)) = self.settings.line.split_once('=')
                    && !key.trim().is_empty()
                {
                    let key = Key::Property(key.trim().to_string());
                    self.settings.draft.insert(key, value.to_string());
                    self.settings.line.clear();
                } else {
                    return Effect::toast(Kind::Warning, words::bad_line());
                }
            }
            Message::Default(key) => {
                self.settings
                    .draft
                    .insert(Key::Property(key), String::new());
            }
            Message::Reveal(key) => {
                let (servers, name) = (servers(env), self.name.clone());
                return Do::Run(Task::future(async move {
                    let asked = key.clone();
                    let value = background(move || {
                        let server = servers()?.get(&name).map_err(error)?;
                        let properties = server.properties().map_err(error)?;
                        Ok(sanitize(properties.get(&asked).unwrap_or_default()))
                    });
                    let value = value.await.unwrap_or_default();
                    Page::Settings(Message::Revealed(key, Typed(value)))
                }))
                .into();
            }
            Message::Revealed(key, value) => self.settings.revealed = Some((key, value)),
            Message::Hide => self.settings.revealed = None,
            Message::Discard => self.settings.draft.clear(),
            Message::Save => {
                if let Err(wrong) = check_draft(&self.settings.draft) {
                    return Effect::toast(Kind::Warning, wrong);
                }
                let draft = self.settings.draft.clone();
                let (servers, name) = (servers(env), self.name.clone());
                let title = words::saving(&name);
                let job = Job::files(title, Changed::Servers, move || {
                    store(&servers()?, &name, &draft)
                });
                return Do::Start(job).into();
            }
            Message::AskChange => {
                if let Some(refused) = self.refused() {
                    return refused;
                }
                if let Some(stored) = stored {
                    self.open = Some(Open::Change(Change {
                        version: stored.version.clone(),
                        core: stored.core,
                        build: String::new(),
                        builds: None,
                        downgrade: false,
                        asked: 0,
                        jar: stored.jar.clone(),
                        jars: stored.jars.clone(),
                    }));
                    return self.builds();
                }
            }
            Message::Version(version) => {
                if let Some(change) = self.change_of() {
                    change.version = version;
                    return self.builds();
                }
            }
            Message::Core(core) => {
                if let Some(change) = self.change_of() {
                    change.core = core;
                    return self.builds();
                }
            }
            Message::Build(build) => {
                if let Some(change) = self.change_of() {
                    change.build = build;
                }
            }
            Message::Jar(jar) => {
                if let Some(change) = self.change_of() {
                    change.jar = Some(jar);
                }
            }
            Message::Builds(asked, found) => {
                if let Some(change) = self.change_of()
                    && change.asked == asked
                {
                    change.builds = Some(found);
                }
            }
            Message::Downgrade(on) => {
                if let Some(change) = self.change_of() {
                    change.downgrade = on;
                }
            }
            Message::Change => {
                if let Some(refused) = self.refused() {
                    return refused;
                }
                let Some(Open::Change(wanted)) = self.open.take() else {
                    return Effect::none();
                };
                let mut change = ServerChange::default();
                change.version = Some(wanted.version.trim().to_string());
                change.core = Some(wanted.core);
                let newest = wanted.build.is_empty() || wanted.build == words::newest();
                change.build = (!newest).then_some(wanted.build);
                if wanted.core == ServerCore::Custom {
                    change.jar = wanted.jar;
                }
                change.allow_downgrade = wanted.downgrade;
                let (servers, name) = (servers(env), self.name.clone());
                let title = words::changing(&name);
                let job = Job::online(title, Changed::Servers, move |progress| async move {
                    let told = progress.clone();
                    let servers = servers()?;
                    let done = servers
                        .change(&name, &change, move |event| report(&told, event))
                        .await
                        .map_err(error)?;
                    Ok(words::changed(&name, &sanitize(&done.to)))
                })
                .whole();
                return Do::Start(job).into();
            }
        }
        Effect::none()
    }

    pub(super) fn settings_view<'a>(
        &'a self,
        env: &'a Env,
        server: &'a Row,
        stored: &'a Stored,
    ) -> Element<'a, Page> {
        let ui = &env.ui;
        let page = Page::Settings;
        let state = &self.settings;
        let value = |key: &Key| -> &'a str {
            state
                .draft
                .get(key)
                .or_else(|| stored.values.get(key))
                .map_or("", String::as_str)
        };
        let field = |key: Key, id, hint: &str| {
            let now = value(&key);
            input::field(ui, id, hint, now, false, move |t| {
                page(Message::Set(key.clone(), Typed(t)))
            })
        };

        let build = stored.build.as_deref().map(|b| format!(" {}", sanitize(b)));
        let runs = format!(
            "{}{} · Minecraft {}",
            core_text(stored.core, stored.jar.as_deref()),
            build.unwrap_or_default(),
            sanitize(&stored.version)
        );
        let change = text_button(ui, words::change())
            .icon(Icon::Loader)
            .on_press_maybe(server.off().then(|| page(Message::AskChange)));
        let program = column![
            row![container(ui.text(runs)).width(Fill), change]
                .spacing(8)
                .align_y(Center),
            (!server.off()).then(|| ui.small(words::needs_stop()).color(ui.c.text_quiet))
        ]
        .spacing(6);

        let auto = switch(
            ui,
            words::auto_restart(),
            value(&Key::AutoRestart) == "true",
            move |on| {
                let text = if on { "true" } else { "" };
                page(Message::Set(Key::AutoRestart, Typed(text.into())))
            },
        );
        let chosen = Some(value(&Key::Icon)).filter(|name| !name.is_empty());
        let icon = icon_grid(ui, &env.images, &stored.icons, chosen, move |name| {
            page(Message::Set(Key::Icon, Typed(name.unwrap_or_default())))
        });
        let launch = column![
            labelled(
                ui,
                words::ram(),
                field(Key::Ram, "ram", "4G"),
                Some(words::ram_help()),
                None
            ),
            auto,
            labelled(
                ui,
                words::keep(),
                field(Key::Keep, "keep-before", ""),
                Some(words::keep_help()),
                None
            ),
            labelled(
                ui,
                words::backup_every(),
                field(Key::Every, "backup-every", ""),
                Some(if server.core == ServerCore::Folia {
                    words::backup_every_folia()
                } else {
                    words::backup_every_help()
                }),
                None
            ),
            labelled(
                ui,
                words::backup_every_keep(),
                field(Key::EveryKeep, "backup-every-keep", ""),
                Some(words::backup_every_keep_help()),
                None
            ),
            labelled(
                ui,
                words::java(),
                path::with_browse(ui, field(Key::Java, "java", ""), page(Message::BrowseJava)),
                Some(words::java_help()),
                None
            ),
            labelled(ui, words::jvm(), field(Key::Jvm, "jvm", ""), None, None),
            labelled(ui, words::icon(), icon, None, None),
        ]
        .spacing(12);

        let find = state.find.to_lowercase();
        let mut keys: Vec<&Key> = stored.values.keys().chain(state.draft.keys()).collect();
        keys.sort();
        keys.dedup();
        let lines = keys.into_iter().filter_map(|key| {
            let Key::Property(name) = key else {
                return None;
            };
            if !name.to_lowercase().contains(&find) {
                return None;
            }
            let secret = is_secret_property(name);
            let changed = state.draft.contains_key(key);
            let label = ui
                .sized(sanitize(name), ui.sm())
                .font(ui.fonts.mono)
                .color(if changed { ui.c.title } else { ui.c.text });
            let id = "property";
            let shown = state.revealed.as_ref().filter(|r| &r.0 == name);
            let input: Element<_> = if let Some((_, Typed(secret))) = shown {
                ui.sized(secret.as_str(), ui.sm())
                    .font(ui.fonts.mono)
                    .into()
            } else if secret {
                let set = stored.secrets.contains(name);
                let hint = if set {
                    format!("{}. {}", words::hidden(), words::new_secret())
                } else {
                    String::new()
                };
                let typed = state.draft.get(key).map_or("", String::as_str);
                let key = key.clone();
                input::field(ui, id, &hint, typed, false, move |t| {
                    page(Message::Set(key.clone(), Typed(t)))
                })
                .secure(true)
                .into()
            } else {
                field(key.clone(), id, "").into()
            };
            let reveal = stored.secrets.contains(name).then(|| {
                let (label, shape, message) = if shown.is_some() {
                    (words::hide(), Icon::EyeOff, Message::Hide)
                } else {
                    (words::show(), Icon::Eye, Message::Reveal(name.clone()))
                };
                icon_button(ui, shape, label, true, page(message))
            });
            let back = icon_button(
                ui,
                Icon::Undo,
                words::default(),
                true,
                page(Message::Default(name.clone())),
            );
            Some(
                row![
                    container(label).width(Fill),
                    container(input).width(260),
                    container(row![reveal, back].spacing(4)).align_right(72)
                ]
                .spacing(8)
                .padding([4, 0])
                .align_y(Center)
                .into(),
            )
        });
        let search = search(
            ui,
            "find-property",
            words::search_properties(),
            &state.find,
            280.0,
            move |t| page(Message::Find(t)),
        );
        let line = input::field(ui, "line", "KEY=VALUE", &state.line, false, move |t| {
            page(Message::Line(t))
        })
        .on_submit(page(Message::AddLine));
        let add = text_button(ui, words::add()).on_press(page(Message::AddLine));
        let all = column![
            search,
            list(ui, lines),
            row![line, add].spacing(8).align_y(Center)
        ]
        .spacing(8);

        let dirty = !state.draft.is_empty();
        let save = row![
            text_button(ui, words::save())
                .icon(Icon::Save)
                .primary()
                .on_press_maybe(dirty.then(|| page(Message::Save))),
            text_button(ui, words::discard())
                .ghost()
                .on_press_maybe(dirty.then(|| page(Message::Discard))),
        ]
        .spacing(8);
        let content = column![
            save,
            section(ui, words::program(), None, None, program),
            section(ui, words::launch_settings(), None, None, launch),
            section(ui, words::properties(), None, None, all),
        ]
        .spacing(24);
        container(content).max_width(900).into()
    }
}

pub(super) fn dialog<'a>(env: &'a Env, change: &'a Change) -> Dialog<'a, Page> {
    let ui = &env.ui;
    let page = Page::Settings;
    // Only a server that has a jar of its own can keep or change one
    let cores = ServerCore::ALL
        .into_iter()
        .filter(|c| *c != ServerCore::Custom || change.jar.is_some());
    let cores: Vec<CoreName> = cores.map(CoreName).collect();
    let custom = change.core == ServerCore::Custom;
    let jar = custom.then(|| {
        let chosen = change.jar.clone();
        select(ui, change.jars.clone(), chosen, move |j| {
            page(Message::Jar(j))
        })
    });
    let core = select(ui, cores, Some(CoreName(change.core)), move |c| {
        page(Message::Core(c.0))
    });
    let version = input::field(ui, "version", "1.21.1", &change.version, false, move |t| {
        page(Message::Version(t))
    });
    let build: Option<Element<_>> =
        (!custom && change.core != ServerCore::Vanilla).then(|| match &change.builds {
            None => ui.muted(words::builds_loading()).into(),
            Some(Err(e)) => ui.muted(e.as_str()).color(ui.c.error.text).into(),
            Some(Ok(all)) if all.is_empty() => {
                ui.muted(words::no_build()).color(ui.c.warning.text).into()
            }
            Some(Ok(all)) => {
                let mut ids = vec![words::newest().to_string()];
                ids.extend(all.iter().map(|b| b.id.clone()));
                let chosen = if change.build.is_empty() {
                    words::newest().to_string()
                } else {
                    change.build.clone()
                };
                select(ui, ids, Some(chosen), move |b| page(Message::Build(b)))
            }
        });
    let found = custom
        || change.core == ServerCore::Vanilla
        || matches!(&change.builds, Some(Ok(all)) if !all.is_empty());
    let body = column![
        labelled(ui, words::core(), core, None, None),
        jar.map(|j| labelled(ui, words::server_jar(), j, None, None)),
        labelled(ui, words::version(), version, None, None),
        build.map(|b| labelled(ui, words::build(), b, None, None)),
        check(ui, words::downgrade(), change.downgrade, move |on| page(
            Message::Downgrade(on)
        )),
        ui.small(words::change_text()).color(ui.c.text_quiet),
    ]
    .spacing(12);
    let ready = found && !change.version.trim().is_empty();
    let button = text_button(ui, words::change_button())
        .primary()
        .on_press_maybe(ready.then(|| page(Message::Change)));
    form(env, words::change_title(), body, vec![button.into()])
}
