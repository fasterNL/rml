//! The directories, the check of the setup and what is installed.

use std::sync::OnceLock;

use iced::widget::{column, container, row, space};
use iced::{Center, Fill, Task};
use rmlib::core::cancellation::CancellationToken;
use rmlib::core::config::set_path;
use rmlib::core::dir_size::{DirSize, data_dirs, dir_size};

#[cfg(feature = "discord")]
use super::discord::part as discord;
use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::pick::NoPicker;
use crate::gui::pick::{self, Ask};
use crate::gui::prefs::Change;
use crate::gui::route::{Route, Section};
use crate::gui::strings::path as paths;
use crate::gui::strings::size;
use crate::gui::strings::{self, settings as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::Element;
use crate::gui::widgets::button::{icon_button, text_button};
use crate::gui::widgets::data::{badge, list, properties, section};
use crate::gui::widgets::dialog::{self, Confirm, Dialog};
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::input::{self, switch};
use crate::gui::widgets::path::{self, Act};
use crate::shared::library::short;
use crate::shared::menu_entry;
use crate::shared::release;
use crate::shared::setup::{self, Check, Directory};
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error};

const FIELD: &str = "settings-folder";

#[derive(Default)]
pub struct Settings {
    dirs: Option<Outcome<Vec<Directory>>>,
    sizes: Vec<(&'static str, DirSize)>,
    /// Only the answers of the last load count.
    asked: u64,
    /// Stops the counting of the sizes.
    cancel: CancellationToken,
    /// The folder that is changed, and what is typed.
    change: Option<(&'static str, String)>,
    wrong: Option<&'static str>,
    network: bool,
    checking: bool,
    checks: Option<Outcome<Vec<Check>>>,
    asking_release: bool,
    release: Option<Outcome<release::Check>>,
    /// Whether `rml` is in the application menu.
    entry: bool,
    #[cfg(feature = "discord")]
    discord: discord::Part,
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, Outcome<Vec<Directory>>),
    Sized(u64, &'static str, Option<DirSize>),
    Reload,
    Change(&'static str),
    Picked(&'static str, crate::gui::pick::Picked),
    Typed(String),
    Save,
    Close,
    Path(Act),
    Default(&'static str),
    Network(bool),
    Check,
    Checked(Outcome<Vec<Check>>),
    Offline(bool),
    Copy(String),
    Go(Route),
    AskRestore,
    Restore,
    CheckUpdates,
    Release(Outcome<release::Check>),
    CheckOnOpen(bool),
    OpenRelease(String),
    /// Add `rml` to the application menu, or take it out.
    Entry(bool),
    EntryThere(bool),
    #[cfg(feature = "discord")]
    Discord(discord::Message),
}

async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Outcome<T> + Send + 'static,
) -> Outcome<T> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|_| Err(strings::internal_error().into()))
}

/// Counts every data directory in the background.
fn count(asked: u64, cancel: CancellationToken) -> Task<Message> {
    let found = Task::future(async {
        let dirs = background(|| data_dirs().map_err(error)).await;
        dirs.unwrap_or_default()
    });
    found.then(move |dirs| {
        let one = |(kind, dir): (_, std::path::PathBuf)| {
            let key = setup::size_key(kind)?;
            let cancel = cancel.clone();
            Some(Task::future(async move {
                let done = tokio::task::spawn_blocking(move || dir_size(&dir, &cancel)).await;
                Message::Sized(asked, key, done.ok().flatten())
            }))
        };
        Task::batch(dirs.into_iter().filter_map(one))
    })
}

fn set(env: &Env, key: &'static str, value: Option<String>) -> Effect<Message> {
    if env.fixed.is_some() {
        return Effect::none();
    }
    let title = words::saving(words::folder(key).0);
    Do::Start(Job::files(title, Changed::Library, move || {
        set_path(key, value.as_deref()).map_err(error)?;
        Ok(words::saved().into())
    }))
    .into()
}

/// The versions of rml and of what it is built of, with their modules.
fn about() -> &'static [(&'static str, String); 3] {
    static ABOUT: OnceLock<[(&str, String); 3]> = OnceLock::new();
    ABOUT.get_or_init(|| {
        let rmlib: Vec<&str> = rmlib::available_modules().iter().map(|m| m.name).collect();
        let modules = musutils::available_modules();
        let musutils: Vec<&str> = modules.iter().map(|m| m.name).collect();
        [
            ("rml", env!("CARGO_PKG_VERSION").to_string()),
            (
                "rmlib",
                format!("{} ({})", rmlib::VERSION, rmlib.join(", ")),
            ),
            (
                "musutils",
                format!("{} ({})", musutils::VERSION, musutils.join(", ")),
            ),
        ]
    })
}

impl Settings {
    fn load(&mut self, env: &Env) -> Effect<Message> {
        self.cancel.cancel();
        self.cancel = CancellationToken::new();
        self.asked += 1;
        self.sizes.clear();
        // Tests have no directories of their own for paths.json
        if env.fixed.is_some() {
            return Effect::none();
        }
        let asked = self.asked;
        let entry = Task::future(async {
            let there =
                background(|| Ok(menu_entry::SUPPORTED && menu_entry::installed().is_some()));
            Message::EntryThere(there.await.unwrap_or(false))
        });
        let rows =
            Task::future(
                async move { Message::Loaded(asked, background(setup::directories).await) },
            );
        Do::Run(Task::batch([
            rows,
            entry,
            count(asked, self.cancel.clone()),
        ]))
        .into()
    }

    fn directory(&self, key: &str) -> Option<&Directory> {
        let all = self.dirs.as_ref()?.as_ref().ok()?;
        all.iter().find(|one| one.key == key)
    }

    fn folders<'a>(&'a self, env: &'a Env, dirs: &'a [Directory]) -> Element<'a, Message> {
        let ui = &env.ui;
        let rows = dirs.iter().map(|one| {
            let (name, about) = words::folder(one.key);
            let used = if one.overridden {
                sanitize(&one.path.display().to_string())
            } else {
                sanitize(&short(&one.path))
            };
            let changed = one.configured != one.default;
            let (mark, note) = if one.overridden {
                (
                    Some((ui.c.info, words::environment())),
                    words::overridden(one.key),
                )
            } else if !one.writable {
                (
                    Some((ui.c.error, words::read_only())),
                    words::default_is(&one.default),
                )
            } else if changed {
                (None, words::default_is(&one.default))
            } else if !one.exists {
                (None, words::made_when_needed().into())
            } else {
                (None, about.into())
            };
            let mark = mark.map(|(tone, word)| badge(ui, Some(tone), None, word));
            let size = self
                .sizes
                .iter()
                .find(|s| s.0 == one.key)
                .map(|s| size(s.1.bytes));
            // Saved accounts are not counted
            let size = size.unwrap_or_else(|| "—".into());
            let change = text_button(ui, words::change())
                .small()
                .on_press(Message::Change(one.key));
            let back = (changed && !one.overridden).then(|| {
                icon_button(
                    ui,
                    Icon::Undo,
                    words::to_default(),
                    true,
                    Message::Default(one.key),
                )
            });
            let words = column![
                row![ui.sized(used, ui.sm()).font(ui.fonts.mono), mark]
                    .spacing(8)
                    .align_y(Center),
                ui.small(note).color(ui.c.text_quiet),
            ]
            .spacing(2);
            row![
                container(ui.strong(name)).width(128),
                container(words).width(Fill),
                container(ui.small(size)).align_right(72),
                path::small(ui, Act::Open(one.path.clone()), Message::Path),
                container(row![change, back].spacing(4).align_y(Center)).align_right(112),
            ]
            .spacing(12)
            .padding([ui.size.row_y, 0.0])
            .align_y(Center)
            .into()
        });
        list(ui, rows)
    }
}

impl Page for Settings {
    type Message = Message;

    fn open(&mut self, _: &Route, env: &Env) -> Effect<Message> {
        (self.change, self.wrong) = (None, None);
        let effect = self.load(env);
        #[cfg(feature = "discord")]
        let effect = effect.and_all(self.discord.load(env).map(Message::Discord));
        effect
    }

    #[cfg(feature = "discord")]
    fn every(&self) -> Option<std::time::Duration> {
        self.discord.every()
    }

    #[cfg(feature = "discord")]
    fn poll(&mut self, env: &Env) -> Effect<Message> {
        self.discord.load(env).map(Message::Discord)
    }

    fn close(&mut self) {
        self.cancel.cancel();
    }

    fn changed(&mut self, _: Changed, env: &Env) -> Effect<Message> {
        self.load(env)
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Loaded(asked, dirs) if asked == self.asked => {
                self.dirs = Some(dirs.map_err(|e| clean(&e)));
            }
            Message::Sized(asked, key, Some(size)) if asked == self.asked => {
                self.sizes.push((key, size));
            }
            Message::Loaded(..) | Message::Sized(..) => {}
            Message::Reload => return self.load(env),
            Message::Change(key) => {
                if let Some(one) = self.directory(key) {
                    let ask = Ask::folder(paths::folder()).from(&one.configured);
                    return pick::ask(env, ask, move |picked| Message::Picked(key, picked));
                }
            }
            Message::Picked(key, Ok(Some(path))) => {
                self.change = Some((key, path.display().to_string()));
                self.wrong = None;
                return self.update(Message::Save, env);
            }
            Message::Picked(_, Ok(None)) => {}
            // Without a picker the path is typed
            Message::Picked(key, Err(NoPicker)) => {
                if let Some(one) = self.directory(key) {
                    self.change = Some((key, one.configured.clone()));
                    self.wrong = None;
                    let focus = iced::widget::operation::focus(iced::widget::Id::new(FIELD));
                    return Effect::from(Do::Run(focus))
                        .and_all(Effect::toast(Kind::Warning, paths::no_picker()));
                }
            }
            Message::Path(act) => return act.effect(),
            Message::Typed(text) => {
                if let Some(change) = &mut self.change {
                    change.1 = text;
                    self.wrong = None;
                }
            }
            Message::Save => {
                let Some((key, text)) = &self.change else {
                    return Effect::none();
                };
                let text = text.trim().to_string();
                // A relative one would depend on where rml is started
                if !musutils::fs::expand(&text).is_absolute() {
                    self.wrong = Some(words::not_absolute());
                    return Effect::none();
                }
                let key = *key;
                self.change = None;
                return set(env, key, Some(text));
            }
            Message::Close => self.change = None,
            Message::Default(key) => return set(env, key, None),
            Message::Network(on) => self.network = on,
            Message::Check => {
                self.checking = true;
                let network = self.network && !env.offline;
                let skipped = self.network && env.offline;
                return Do::Run(Task::future(async move {
                    let mut checks = background(setup::check).await;
                    if let Ok(all) = &mut checks {
                        if network {
                            let failed = rmlib::core::version::fetch_list().await.err();
                            all.push(Check {
                                ok: failed.is_none(),
                                text: match failed {
                                    None => words::reached().into(),
                                    Some(e) => words::not_reached(&clean(&e.to_string())),
                                },
                            });
                        } else if skipped {
                            all.push(Check {
                                ok: false,
                                text: words::not_asked().into(),
                            });
                        }
                    }
                    Message::Checked(checks)
                }))
                .into();
            }
            Message::Checked(checks) => {
                self.checking = false;
                self.checks = Some(checks.map_err(|e| clean(&e)));
            }
            Message::Offline(on) => return Do::Offline(on).into(),
            Message::Copy(text) => {
                return Effect::toast(Kind::Success, strings::copied())
                    .and(Do::Run(iced::clipboard::write(text)));
            }
            Message::Go(route) => return Do::Go(route).into(),
            Message::CheckUpdates => {
                if env.offline {
                    return Effect::toast(Kind::Warning, words::offline_no_check());
                }
                // Tests ask nothing of the network
                if env.fixed.is_some() {
                    return Effect::none();
                }
                self.asking_release = true;
                return Do::Run(Task::perform(release::check(), Message::Release)).into();
            }
            Message::Release(found) => {
                self.asking_release = false;
                self.release = Some(found.map_err(|e| clean(&e)));
            }
            Message::CheckOnOpen(on) => return Do::Set(Change::CheckUpdates(on)).into(),
            Message::OpenRelease(url) => return Do::Open(url.into()).into(),
            Message::Entry(add) => {
                // Tests leave the menu of the user alone
                if env.fixed.is_some() {
                    return Effect::none();
                }
                let title = words::app_menu();
                let job = Job::files(title, Changed::Library, move || {
                    if add {
                        menu_entry::install()?;
                        Ok(words::menu_added().into())
                    } else {
                        menu_entry::remove()?;
                        Ok(words::menu_removed().into())
                    }
                });
                return Do::Start(job).into();
            }
            Message::EntryThere(there) => self.entry = there,
            Message::AskRestore => {
                return Do::Confirm(Confirm {
                    title: words::restore_title().into(),
                    text: words::restore_text().into(),
                    button: words::restore_button(),
                    danger: true,
                    word: None,
                    yes: Message::Restore,
                })
                .into();
            }
            Message::Restore => {
                if env.fixed.is_none() {
                    let job = Job::files(words::restoring(), Changed::Library, || {
                        setup::restore_defaults()?;
                        Ok(words::restored().into())
                    });
                    return Effect::from(Do::Start(job)).and(Do::ForgetImages);
                }
            }
            #[cfg(feature = "discord")]
            Message::Discord(message) => {
                return self.discord.update(message, env).map(Message::Discord);
            }
        }
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let reload = text_button(&env.ui, words::reload())
            .icon(Icon::Refresh)
            .on_press(Message::Reload);
        Header {
            subtitle: words::subtitle().into(),
            actions: vec![reload.into()],
            ..Header::new(strings::nav_settings())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let folders: Element<'a, Message> = match &self.dirs {
            None => feedback::loading_tiles(ui, 1, 3),
            Some(Err(e)) => {
                let again = text_button(ui, strings::try_again()).on_press(Message::Reload);
                let restore = text_button(ui, words::restore())
                    .danger()
                    .on_press(Message::AskRestore);
                feedback::failed(
                    ui,
                    words::unreadable(),
                    e,
                    vec![again.into(), restore.into()],
                )
            }
            Some(Ok(dirs)) => self.folders(env, dirs),
        };
        let note = ui.small(words::not_moved()).color(ui.c.text_quiet);

        let run = text_button(ui, words::run_check())
            .icon(Icon::Check)
            .on_press_maybe((!self.checking).then_some(Message::Check));
        let net = switch(ui, words::network(), self.network, Message::Network);
        let results: Option<Element<'a, Message>> = match &self.checks {
            _ if self.checking => Some(ui.muted(words::checking()).into()),
            None => None,
            Some(Err(e)) => Some(ui.muted(e.as_str()).color(ui.c.error.text).into()),
            Some(Ok(all)) => Some(list(
                ui,
                all.iter().map(|one| {
                    let (tone, word) = if one.ok {
                        (ui.c.success, words::ok())
                    } else {
                        (ui.c.warning, words::warning())
                    };
                    row![
                        container(badge(ui, Some(tone), None, word)).width(112),
                        ui.text(one.text.as_str()).width(Fill)
                    ]
                    .spacing(8)
                    .padding([ui.size.row_y, 0.0])
                    .into()
                }),
            )),
        };
        let checks = column![row![run, net].spacing(16).align_y(Center), results].spacing(8);

        let offline = column![
            switch(ui, words::offline(), env.offline, Message::Offline),
            ui.small(words::offline_about()).color(ui.c.text_quiet)
        ]
        .spacing(4);
        let link =
            |label, section| text_button(ui, label).on_press(Message::Go(Route::Section(section)));
        let other = column![
            offline,
            row![
                link(words::open_appearance(), Section::Appearance),
                link(words::open_clean(), Section::Clean)
            ]
            .spacing(8)
        ]
        .spacing(12);

        let check = text_button(ui, words::check_updates())
            .icon(Icon::Refresh)
            .on_press_maybe((!self.asking_release).then_some(Message::CheckUpdates));
        let found: Option<Element<'a, Message>> = match &self.release {
            _ if self.asking_release => Some(ui.muted(words::checking_updates()).into()),
            None => None,
            Some(Err(e)) => Some(ui.muted(e.as_str()).color(ui.c.error.text).into()),
            Some(Ok(found)) if found.newer => {
                let open = text_button(ui, words::open_release())
                    .primary()
                    .on_press(Message::OpenRelease(found.url.clone()));
                let text = ui.text(words::newer_release(sanitize(&found.latest)));
                Some(row![text, open].spacing(12).align_y(Center).into())
            }
            Some(Ok(_)) => Some(ui.text(words::up_to_date(release::CURRENT)).into()),
        };
        let updates = column![
            row![check, found].spacing(16).align_y(Center).wrap(),
            switch(
                ui,
                words::check_on_open(),
                env.prefs.check_updates,
                Message::CheckOnOpen
            ),
        ]
        .spacing(12);
        let entry = menu_entry::SUPPORTED.then(|| {
            let button = if self.entry {
                text_button(ui, words::menu_remove()).on_press(Message::Entry(false))
            } else {
                text_button(ui, words::menu_add())
                    .icon(Icon::Plus)
                    .on_press(Message::Entry(true))
            };
            section(ui, words::app_menu(), None, None, row![button])
        });

        #[cfg(feature = "discord")]
        let discord = Some(self.discord.view(env).map(Message::Discord));
        #[cfg(not(feature = "discord"))]
        let discord: Option<Element<'a, Message>> = None;

        let path = musutils::fs::config::config_path("rml", "paths.json");
        let path = if env.fixed.is_some() {
            env.dir.join("paths.json")
        } else {
            path
        };
        let shown = sanitize(&short(&path));
        let file = row![
            ui.sized(shown, ui.sm()).font(ui.fonts.mono),
            icon_button(
                ui,
                Icon::Copy,
                words::copy(),
                true,
                Message::Copy(path.display().to_string())
            ),
            space().width(Fill),
            text_button(ui, words::restore())
                .ghost()
                .on_press(Message::AskRestore),
        ]
        .spacing(8)
        .align_y(Center);

        let copied: Vec<String> = about().iter().map(|(n, v)| format!("{n} {v}")).collect();
        let copy = text_button(ui, words::copy())
            .small()
            .ghost()
            .on_press(Message::Copy(copied.join("\n")));

        let content = column![
            section(ui, words::folders(), None, Some(note.into()), folders),
            section(ui, words::check_setup(), None, None, checks),
            section(ui, words::network_part(), None, None, other),
            section(ui, words::updates(), None, None, updates),
            entry,
            discord,
            section(ui, words::file(), None, None, file),
            section(
                ui,
                words::about(),
                None,
                Some(copy.into()),
                properties(
                    ui,
                    about().iter().map(|(name, value)| (*name, value.as_str()))
                )
            ),
        ]
        .spacing(32);
        container(content).max_width(960).into()
    }

    fn dialog<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        let ui = &env.ui;
        let (key, text) = self.change.as_ref()?;
        let field = input::field(ui, FIELD, "", text, self.wrong.is_some(), Message::Typed);
        Some(dialog::form(
            ui,
            &words::folder_title(words::folder(key).0),
            (words::folder_word(), field),
            words::not_moved_help(),
            self.wrong,
            (words::save(), Message::Save),
            Message::Close,
        ))
    }
}

#[cfg(all(test, feature = "discord"))]
impl Settings {
    pub fn discord(&mut self) -> &mut discord::Part {
        &mut self.discord
    }
}
