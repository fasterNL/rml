//! One instance with its tabs. This file has what all tabs share; each group of
//! tabs is a file of its own, with its messages, its changes and its drawing.

mod actions;
mod content;
mod friends;
mod load;
mod overview;
mod pack;
mod settings;
mod snapshots;
mod worlds;

use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::{Id, column, container, row, space};
use iced::{Center, Fill, Task};
use rmlib::extra::instances::Instances;

use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::games::Spec;
use crate::gui::icons::Icon;
use crate::gui::images::{Picture, block};
use crate::gui::route::{InstanceTab, Route, Section};
use crate::gui::strings::{self, instance as words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::{icon_button, text_button};
use crate::gui::widgets::console::{Log, Position};
use crate::gui::widgets::dialog::{self, Dialog};
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::input::tabs;
use crate::gui::widgets::menu::{Item, menu};
use crate::gui::widgets::path::{self, Act};
use crate::gui::widgets::popup::{Place, popup};
use crate::gui::widgets::{Element, picture, slot};
use crate::shared::Outcome;
use crate::shared::content::ContentKind;
use crate::shared::text::{clean, sanitize};

use load::{Data, load};

/// How many rows of a long list are drawn at once.
const PART: usize = 100;

#[derive(Default)]
pub struct InstancePage {
    name: String,
    tab: Option<InstanceTab>,
    data: Option<Arc<Data>>,
    /// What went wrong when it was read the last time.
    error: Option<String>,
    /// How often it was asked for: only the last answer counts.
    asked: u64,
    /// The name it gets from a job that waits or runs.
    renaming: Option<String>,
    menu: Option<HeaderMenu>,
    /// The dialog over the page.
    open: Option<Open>,
    /// How often a plan of an upgrade was asked for.
    asked_plan: u64,
    content: content::State,
    worlds: worlds::State,
    made: friends::Made,
    settings: settings::State,
    /// The log of the last run, and where it is scrolled to.
    log: Log,
    position: Position,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderMenu {
    Play,
    More,
}

/// What a dialog is about.
#[derive(Debug)]
enum Open {
    Content(content::Dialogs),
    Worlds(worlds::Dialogs),
    Snapshots(snapshots::Dialogs),
    Actions(actions::Dialogs),
    Pack(pack::Asked),
    Friends(friends::Dialogs),
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, Outcome<Arc<Data>>),
    Reload,
    Tab(InstanceTab),
    Go(Route),
    Folder(PathBuf),
    Path(Act),
    Copy(String),
    Menu(HeaderMenu),
    CloseMenu,
    /// Closes the dialog.
    Close,
    /// Whether offline.
    Play(bool),
    PlayWorld(String),
    Join(String),
    Stop,
    Content(content::Message),
    Pack(pack::Message),
    Worlds(worlds::Message),
    Snapshots(snapshots::Message),
    Actions(actions::Message),
    Settings(settings::Message),
    Friends(friends::Message),
    Scrolled(Position),
}

impl InstancePage {
    fn tab(&self) -> InstanceTab {
        self.tab.unwrap_or(InstanceTab::Overview)
    }

    fn load(&mut self, env: &Env) -> Effect<Message> {
        self.asked += 1;
        let (asked, instances) = (self.asked, env.instances());
        let (name, renaming) = (self.name.clone(), self.renaming.clone());
        let own = env.fixed.is_none();
        Do::Run(Task::future(async move {
            let read = move || {
                let instances = instances()?;
                match (load(&instances, &name, own), renaming) {
                    // It was renamed meanwhile
                    (Err(_), Some(new)) => load(&instances, &new, own),
                    (data, _) => data,
                }
            };
            let data = tokio::task::spawn_blocking(read)
                .await
                .unwrap_or_else(|_| Err(strings::internal_error().into()));
            Message::Loaded(asked, data.map(Arc::new).map_err(|e| clean(&e)))
        }))
        .into()
    }

    fn game_key(&self) -> String {
        Spec::instance_key(&self.name)
    }

    fn running(&self, env: &Env) -> bool {
        env.games.is_active(&self.game_key())
    }

    /// The warning for what needs the game closed, if it runs.
    fn refused(&self, env: &Env) -> Option<Effect<Message>> {
        self.running(env)
            .then(|| Effect::toast(Kind::Warning, words::running()))
    }

    /// A change of files that is short and needs the game closed.
    fn job(
        &mut self,
        env: &Env,
        title: impl Into<String>,
        work: impl FnOnce(Instances) -> Outcome<String> + Send + 'static,
    ) -> Effect<Message> {
        if let Some(refused) = self.refused(env) {
            return refused;
        }
        self.open = None;
        let instances = env.instances();
        let work = move || work(instances()?);
        let job = Job::files(title, Changed::Library, work).holds(self.game_key());
        Do::Start(job).into()
    }

    /// A change that the game may run during: it reads the settings at its start.
    fn job_while_open(
        &mut self,
        env: &Env,
        title: impl Into<String>,
        work: impl FnOnce(Instances) -> Outcome<String> + Send + 'static,
    ) -> Effect<Message> {
        let instances = env.instances();
        let work = move || work(instances()?);
        Do::Start(Job::files(title, Changed::Library, work)).into()
    }

    fn focus(id: &'static str) -> Effect<Message> {
        Do::Run(iced::widget::operation::focus(Id::new(id))).into()
    }

    /// The pictures the shown tab needs.
    fn pictures(&self) -> Effect<Message> {
        let Some(data) = &self.data else {
            return Effect::none();
        };
        let mut sources: Vec<_> = data
            .icon_path
            .clone()
            .map(crate::shared::images::Source::File)
            .into_iter()
            .collect();
        sources.extend(match self.tab() {
            InstanceTab::Overview => overview::pictures(data),
            InstanceTab::Mods => self.content.pictures(data, ContentKind::Mods),
            InstanceTab::ResourcePacks => self.content.pictures(data, ContentKind::Packs),
            InstanceTab::Worlds => worlds::world_pictures(data),
            InstanceTab::Servers => self.worlds.server_pictures(data),
            InstanceTab::Screenshots => self.worlds.shot_pictures(data),
            InstanceTab::Settings => data.icons.pictures().collect(),
            _ => Vec::new(),
        });
        Effect(sources.into_iter().map(Do::Image).collect())
    }

    fn accept(&mut self, data: Arc<Data>, env: &Env) -> Effect<Message> {
        let mut effect = Effect::none();
        if data.instance.name != self.name {
            self.name.clone_from(&data.instance.name);
            self.renaming = None;
            effect = effect.and(Do::Go(Route::Instance {
                name: self.name.clone(),
                tab: self.tab(),
            }));
        }
        self.content.loaded(&data);
        self.log = Log::default();
        self.log.extend(data.log.iter().cloned());
        self.settings.loaded(&data, env);
        self.data = Some(data);
        self.error = None;
        effect.0.extend(self.pictures().0);
        effect
    }

    fn picture<'a>(&'a self, env: &'a Env) -> &'a Picture {
        let own = self.data.as_ref().and_then(|data| {
            let source = crate::shared::images::Source::File(data.icon_path.clone()?);
            env.images.get(&source)
        });
        own.unwrap_or_else(|| {
            block(if self.error.is_some() {
                "unknown"
            } else {
                "grass"
            })
        })
    }

    /// The version, the loader and what else is known in one line.
    fn about(data: &Data) -> String {
        let config = &data.instance.config;
        let version = config.version_id.as_deref().map(sanitize);
        let version = version.unwrap_or_else(|| strings::nothing().into());
        let mut text = strings::minecraft(&version);
        let loader = data.instance.loader();
        text.push_str(" · ");
        text.push_str(strings::loader_name(loader.map(|(l, _)| l.id())));
        if let Some((_, release)) = loader
            && release != "latest"
        {
            text.push(' ');
            text.push_str(&sanitize(release));
        }
        if let Some(user) = &config.username {
            text.push_str(" · ");
            text.push_str(&sanitize(user));
        }
        if data.playtime.total_seconds > 0 {
            let time = strings::hours(data.playtime.total_seconds);
            text.push_str(" · ");
            text.push_str(&crate::gui::strings::played_for(&time));
        }
        text
    }

    fn actions<'a>(&'a self, env: &'a Env) -> Vec<Element<'a, Message>> {
        let ui = &env.ui;
        let Some(data) = &self.data else {
            return Vec::new();
        };
        let play = if self.running(env) {
            let stop = text_button(ui, strings::stop())
                .icon(Icon::Stop)
                .danger()
                .on_press(Message::Stop);
            Element::from(stop)
        } else {
            let play = text_button(ui, words::play_go())
                .icon(Icon::Play)
                .primary()
                .on_press(Message::Play(false));
            let chevron = icon_button(
                ui,
                Icon::ChevronDown,
                words::more_play(),
                false,
                Message::Menu(HeaderMenu::Play),
            );
            let items = (self.menu == Some(HeaderMenu::Play)).then(|| {
                menu(
                    ui,
                    [
                        Item::Do(Icon::Offline, strings::play_offline(), Message::Play(true)),
                        Item::Do(
                            Icon::Sliders,
                            strings::play_options(),
                            Message::Go(Route::Launch(self.name.clone())),
                        ),
                    ],
                )
            });
            let chevron = popup(chevron, items, Place::End, Message::CloseMenu);
            row![play, chevron].spacing(2).align_y(Center).into()
        };
        let more = icon_button(
            ui,
            Icon::More,
            strings::more(),
            false,
            Message::Menu(HeaderMenu::More),
        );
        let items = (self.menu == Some(HeaderMenu::More)).then(|| menu(ui, actions::items(data)));
        let more = popup(more, items, Place::End, Message::CloseMenu);
        vec![play, more.into()]
    }

    fn tabs<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let data = self.data.as_deref();
        let count = |kind: ContentKind| {
            data.and_then(|d| d.content(kind).as_ref().ok())
                .map(Vec::len)
                .filter(|n| *n > 0)
        };
        let worlds = data.and_then(|d| d.worlds.as_ref().ok()).map(Vec::len);
        let snapshots = data.and_then(|d| d.snapshots.as_ref().ok());
        let snapshots = snapshots.map(|(list, _)| list.len());
        let some = |n: Option<usize>| n.filter(|n| *n > 0);
        let list = [
            (InstanceTab::Overview, words::tab_overview(), None),
            (
                InstanceTab::Mods,
                words::tab_mods(),
                count(ContentKind::Mods),
            ),
            (
                InstanceTab::ResourcePacks,
                words::tab_packs(),
                count(ContentKind::Packs),
            ),
            (
                InstanceTab::Shaders,
                words::tab_shaders(),
                count(ContentKind::Shaders),
            ),
            (InstanceTab::Worlds, words::tab_worlds(), some(worlds)),
            (
                InstanceTab::Servers,
                words::tab_servers(),
                count(ContentKind::Servers),
            ),
            (
                InstanceTab::Screenshots,
                words::tab_screenshots(),
                count(ContentKind::Screenshots),
            ),
            (
                InstanceTab::Snapshots,
                words::tab_snapshots(),
                some(snapshots),
            ),
            (InstanceTab::Logs, words::tab_logs(), None),
            (InstanceTab::Settings, words::tab_settings(), None),
        ];
        tabs(&env.ui, list, self.tab(), Message::Tab)
    }
}

impl Page for InstancePage {
    type Message = Message;

    fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
        let Route::Instance { name, tab } = route else {
            return Effect::none();
        };
        if *name != self.name {
            *self = Self {
                name: name.clone(),
                asked: self.asked,
                asked_plan: self.asked_plan,
                ..Self::default()
            };
        }
        self.tab = Some(*tab);
        self.menu = None;
        self.open = None;
        self.load(env)
    }

    fn changed(&mut self, what: Changed, env: &Env) -> Effect<Message> {
        match what {
            Changed::Library => self.load(env),
            Changed::Servers => self.show_made(),
        }
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Loaded(asked, _) if asked != self.asked => {}
            Message::Loaded(_, Ok(data)) => return self.accept(data, env),
            Message::Loaded(_, Err(e)) => (self.data, self.error) = (None, Some(e)),
            Message::Reload => {
                self.error = None;
                return Effect::from(Do::ForgetImages).and_all(self.load(env));
            }
            Message::Tab(tab) => {
                self.tab = Some(tab);
                self.content.reset();
                self.worlds.reset();
                self.position = Position::default();
                let effect = self.pictures();
                return match tab {
                    InstanceTab::Logs => effect.and(Do::Run(overview::log_to_end())),
                    _ => effect,
                };
            }
            Message::Go(route) => {
                self.menu = None;
                self.open = None;
                return Do::Go(route).into();
            }
            Message::Folder(path) => {
                self.menu = None;
                return Do::Open(path).into();
            }
            Message::Path(act) => {
                self.menu = None;
                return act.effect();
            }
            Message::Copy(text) => return Do::Run(iced::clipboard::write(text)).into(),
            Message::Menu(menu) => self.menu = Some(menu),
            Message::CloseMenu => self.menu = None,
            Message::Close => self.open = None,
            Message::Play(offline) => return self.play(offline, None),
            Message::PlayWorld(world) => return self.play(false, Some(["--world", &world])),
            Message::Join(address) => return self.play(false, Some(["--server", &address])),
            Message::Stop => return Do::StopGame(self.game_key()).into(),
            Message::Content(message) => return self.content_update(message, env),
            Message::Worlds(message) => return self.worlds_update(message, env),
            Message::Snapshots(message) => return self.snapshots_update(message, env),
            Message::Actions(message) => return self.actions_update(message, env),
            Message::Pack(message) => return self.pack_update(message, env),
            Message::Settings(message) => return self.settings_update(message, env),
            Message::Friends(message) => return self.friends_update(message, env),
            Message::Scrolled(position) => self.position.moved(position),
        }
        Effect::none()
    }

    fn key(&mut self, key: &iced::keyboard::Key, env: &Env) -> Effect<Message> {
        match key.as_ref() {
            iced::keyboard::Key::Character("/") => Self::focus(content::FILTER),
            iced::keyboard::Key::Character("r") => self.update(Message::Reload, env),
            _ => Effect::none(),
        }
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let library = (
            Section::Library.title().to_string(),
            Route::Section(Section::Library),
        );
        let data = self.data.as_deref();
        let lead = picture(self.picture(env), 72.0);
        Header {
            subtitle: data.map_or_else(String::new, Self::about),
            crumbs: vec![library],
            lead: Some(slot(ui, 72.0, lead)),
            actions: self.actions(env),
            tabs: data.map(|_| self.tabs(env)),
            fill: data.is_some() && matches!(self.tab(), InstanceTab::Logs | InstanceTab::Settings),
            ..Header::new(sanitize(&self.name))
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        if let Some(error) = &self.error {
            let again = text_button(ui, strings::try_again())
                .icon(Icon::Refresh)
                .on_press(Message::Reload);
            let library = text_button(ui, strings::to_library())
                .on_press(Message::Go(Route::Section(Section::Library)));
            let buttons = vec![again.into(), library.into()];
            return feedback::failed(ui, words::failed(), error, buttons);
        }
        let Some(data) = &self.data else {
            return feedback::loading_tiles(ui, 1, 6);
        };
        match self.tab() {
            InstanceTab::Overview => self.overview(env, data),
            InstanceTab::Mods => self.content_view(env, data, ContentKind::Mods),
            InstanceTab::ResourcePacks => self.content_view(env, data, ContentKind::Packs),
            InstanceTab::Shaders => self.content_view(env, data, ContentKind::Shaders),
            InstanceTab::Worlds => self.worlds_view(env, data),
            InstanceTab::Servers => self.servers_view(env, data),
            InstanceTab::Screenshots => self.shots_view(env, data),
            InstanceTab::Snapshots => self.snapshots_view(env, data),
            InstanceTab::Logs => self.logs_view(env, data),
            InstanceTab::Settings => self.settings_view(env, data),
        }
    }

    fn dialog<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        let data = self.data.as_deref()?;
        Some(match self.open.as_ref()? {
            Open::Content(open) => content::dialog(env, open),
            Open::Worlds(open) => worlds::dialog(env, data, open),
            Open::Snapshots(open) => snapshots::dialog(env, open),
            Open::Actions(open) => actions::dialog(env, data, open),
            Open::Pack(open) => pack::dialog(env, open),
            Open::Friends(open) => friends::dialog(env, open),
        })
    }
}

impl InstancePage {
    fn play(&mut self, offline: bool, with: Option<[&str; 2]>) -> Effect<Message> {
        self.menu = None;
        let Some(data) = &self.data else {
            return Effect::none();
        };
        let mut spec = Spec::instance(&self.name, Self::about(data), offline);
        if let Some(args) = with {
            spec = spec.with(args);
        }
        Do::Play(spec).into()
    }
}

// Drawing that the tabs share

/// A line of words at the left and buttons at the right.
fn bar<'a>(
    env: &'a Env,
    left: impl Into<Element<'a, Message>>,
    buttons: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let gap = env.ui.size.gap;
    let buttons = row(buttons).spacing(8).align_y(Center);
    if env.ui.page_width() < 1000.0 {
        column![left.into(), buttons.wrap()].spacing(8).into()
    } else {
        row![left.into(), space().width(Fill), buttons]
            .spacing(gap)
            .align_y(Center)
            .into()
    }
}

/// What a part of the page shows that could not be read.
fn unreadable<'a>(env: &'a Env, error: &'a str, folder: PathBuf) -> Element<'a, Message> {
    let ui = &env.ui;
    let again = text_button(ui, strings::try_again())
        .icon(Icon::Refresh)
        .on_press(Message::Reload);
    let copy = path::folder(ui, &folder, Message::Path);
    let buttons = vec![again.into(), copy];
    feedback::failed(ui, words::part_failed(), error, buttons)
}

/// The button for the rest of a long list.
fn more<'a>(env: &'a Env, left: usize, press: Message) -> Option<Element<'a, Message>> {
    (left > 0).then(|| {
        let button = text_button(&env.ui, words::show_more(left)).on_press(press);
        container(button).center_x(Fill).padding(12).into()
    })
}

/// A dialog of the page: what is shown, with a button that does something.
fn form<'a>(
    env: &'a Env,
    title: impl Into<String>,
    body: impl Into<Element<'a, Message>>,
    action: Option<(&'a str, bool, Message)>,
) -> Dialog<'a, Message> {
    let ui = &env.ui;
    let close = if action.is_some() {
        strings::cancel()
    } else {
        words::close()
    };
    let mut buttons = vec![text_button(ui, close).on_press(Message::Close).into()];
    if let Some((label, danger, message)) = action {
        let button = text_button(ui, label).on_press(message);
        buttons.push(if danger {
            button.danger().into()
        } else {
            button.primary().into()
        });
    }
    let body = container(dialog::scroll(ui, body)).max_height(env.ui.window.height - 220.0);
    Dialog {
        title: title.into(),
        body: body.into(),
        buttons,
        close: Message::Close,
        drawer: false,
    }
}

/// The tests of the whole interface reach the page through these.
#[cfg(test)]
pub mod testing {
    use super::*;

    pub use super::HeaderMenu;
    pub use super::InstancePage;
    pub use super::Message as InstanceMessage;
    pub use super::actions::Message as ActionMessage;
    pub use super::content::Message as ContentMessage;
    pub use super::friends::Message as FriendsMessage;
    pub use super::pack::{Message as PackMessage, repair_without_key};
    pub use super::settings::{Key as SettingKey, Message as SettingsMessage};
    pub use super::snapshots::Message as SnapshotMessage;
    pub use super::worlds::Message as WorldMessage;

    impl InstancePage {
        pub fn data(&self) -> &Data {
            self.data.as_deref().expect("the instance was read")
        }

        pub fn name(&self) -> &str {
            &self.name
        }

        pub fn upgrade(&self) -> Option<Arc<rmlib::extra::instances::UpgradePlan>> {
            match self.open.as_ref()? {
                Open::Content(content::Dialogs::Upgrade(upgrade)) => upgrade.made(),
                _ => None,
            }
        }

        pub fn has_dialog(&self) -> bool {
            self.open.is_some()
        }

        /// As if this could not be read.
        pub fn fail(&mut self, error: &str, env: &Env) -> Effect<Message> {
            self.update(Message::Loaded(self.asked, Err(error.into())), env)
        }

        /// As at the start of loading.
        pub fn forget(&mut self) {
            self.data = None;
            self.error = None;
        }
    }
}
