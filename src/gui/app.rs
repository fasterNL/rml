//! The state of the window, and everything that happens in it.

use std::time::{Duration, Instant};

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::{Size, Subscription, Task, keyboard, mouse, window};
use rmlib::extra::instances::Instances;
use rmlib::extra::profiles::{
    DefaultAccount, ProfileKind, default_account, list_profiles, set_default_account,
};

use super::effect::{Do, Effect};
use super::games::{self, Games, Spec, State as GameState, preparation};
use super::images::{Images, Loaded};
use super::pages::{self, Env, OwnServer, Pages};
use super::palette::{self, Palette, Pick};
use super::prefs::{Backdrop, Change, Mode, Store};
use super::route::{Route, Section};
use super::strings;
use super::tasks::{Changed, Ended, Queue, State as TaskState};
use super::theme::derive::Theme;
use super::theme::{Ui, files::Themes};
use super::widgets::dialog::{CONFIRM_FIELD, Confirm};
use super::widgets::feedback::{Kind, Toast};
use crate::shared::Outcome;
use crate::shared::text::clean;

/// The window when it opens.
pub const SIZE: Size = Size::new(1280.0, 800.0);

/// What is outside of the window.
pub struct Services {
    pub store: Store,
    pub themes: Themes,
    /// The configuration directory of rml.
    pub dir: std::path::PathBuf,
    /// Instead of the configured instances, in tests.
    pub instances: Option<Instances>,
}

impl Services {
    pub fn of_user() -> Self {
        let dir = musutils::fs::config::config_dir("rml");
        super::lang::load(&crate::langs::dir());
        Self {
            store: Store::at(dir.join("gui.json")),
            themes: Themes::load(&dir.join("themes")),
            dir,
            instances: None,
        }
    }
}

pub struct App {
    pub pages: Pages,
    pub env: Env,
    pub route: Route,
    /// Where Back goes, the last at the end.
    pub history: Vec<Route>,
    /// A theme that is edited, drawn instead of the chosen one.
    preview: Option<Theme>,
    /// The picture behind the window.
    pub picture: Option<iced::widget::image::Handle>,
    /// How long the effect behind the window has run.
    pub clock: f32,
    focused: bool,
    /// The system wants a dark window.
    system_dark: bool,
    pub toasts: Vec<Shown>,
    last_toast: u64,
    pub confirm: Option<Confirm<Answer>>,
    /// What is typed to confirm.
    pub typed: String,
    pub tray: bool,
    /// The servers of the user that run.
    pub hosted: Vec<OwnServer>,
    /// They are being looked at.
    looking: bool,
    pub palette: Option<Palette>,
    pub account_menu: bool,
    /// The saved accounts.
    pub accounts: Vec<(String, ProfileKind)>,
    /// The name of the one of `rml profiles default`.
    pub default_account: Option<String>,
    /// Closes as soon as nothing runs any more.
    pub quitting: bool,
}

/// A toast and when it goes away.
pub struct Shown {
    pub id: u64,
    pub toast: Toast,
    until: Instant,
}

/// What a yes means.
#[derive(Clone, Debug)]
pub enum Answer {
    Page(Box<pages::Message>),
    StopGame(String),
    Quit,
}

#[derive(Clone, Debug)]
pub enum Message {
    Page(pages::Message),
    Go(Route),
    Back,
    Task(Ended),
    Game(games::Event),
    Image(Loaded),
    /// Background work of the application itself failed.
    Failed(String),
    Nothing,
    Tick(Instant),
    /// The page shown looks again at what changes by itself.
    Poll,
    Resized(Size),
    System(iced::theme::Mode),
    Key(Key, Modifiers),
    DismissToast(u64),
    /// The effect behind the window moves on.
    Frame,
    Focused(bool),
    /// The picture of this file was read.
    Picture(String, Outcome<Option<iced::widget::image::Handle>>),
    Tray(bool),
    /// Look which servers run.
    LookHosted,
    Hosted(Vec<OwnServer>),
    AccountMenu(bool),
    Accounts(Vec<(String, ProfileKind)>, Option<String>),
    /// Makes it the default one.
    Account(String, ProfileKind),
    Palette,
    PaletteTyped(String),
    PaletteFound(Vec<(String, palette::Group, Route)>),
    /// Enter in its field.
    PaletteChosen,
    PalettePicked(Pick),
    PaletteClosed,
    StopTask(u64),
    DismissTask(u64),
    ClearTasks,
    Typed(String),
    Yes,
    No,
    CloseAsked,
}

/// How often is looked which servers run.
const HOSTED: Duration = Duration::from_secs(3);

/// Steps kept for Back.
const HISTORY: usize = 50;

impl App {
    pub fn new(services: Services, start: Section) -> (Self, Task<Message>) {
        let Services {
            store,
            themes,
            dir,
            instances,
        } = services;
        let (prefs, problem) = store.load();
        super::lang::set(&prefs.language);
        let ui = Ui::new(&prefs, themes.named(&prefs.theme), true, SIZE);
        let mut app = Self {
            pages: Pages::default(),
            env: Env {
                ui,
                prefs,
                store,
                themes,
                images: Images::default(),
                offline: crate::shared::config::read_at(&dir.join("tui.json"))["offline"]
                    == serde_json::Value::Bool(true),
                dir,
                tasks: Queue::default(),
                games: Games::default(),
                now: Instant::now(),
                fixed: instances,
            },
            route: Route::Section(start),
            history: Vec::new(),
            preview: None,
            picture: None,
            clock: 4.0,
            focused: true,
            system_dark: true,
            toasts: Vec::new(),
            last_toast: 0,
            confirm: None,
            typed: String::new(),
            tray: false,
            hosted: Vec::new(),
            looking: false,
            palette: None,
            account_menu: false,
            accounts: Vec::new(),
            default_account: None,
            quitting: false,
        };
        app.restyle();
        let broken: Vec<String> = app
            .env
            .themes
            .problems
            .iter()
            .map(|path| strings::theme_broken(path))
            .collect();
        let languages = super::lang::problems().iter();
        let languages = languages.map(|path| strings::lang_broken(path));
        for problem in problem.into_iter().chain(broken).chain(languages) {
            app.toast(Toast::new(Kind::Warning, problem));
        }
        let page = app.open();
        let system = iced::system::theme().map(Message::System);
        let picture = app.load_picture();
        let accounts = app.load_accounts();
        let hosted = app.look_hosted();
        (app, Task::batch([page, system, picture, accounts, hosted]))
    }

    /// Goes to the first run, which nothing comes before.
    pub fn welcome(&mut self) -> Task<Message> {
        self.route = Route::Welcome;
        self.open()
    }

    pub fn title(&self) -> String {
        strings::app().into()
    }

    pub fn theme(&self) -> iced::Theme {
        self.env.ui.base.clone()
    }

    pub fn style(&self, _: &iced::Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: self.env.ui.c.bg,
            text_color: self.env.ui.c.text,
        }
    }

    pub fn scale(&self) -> f32 {
        self.env.prefs.scale
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let busy = !self.env.tasks.idle()
            || self.env.games.active().next().is_some()
            || !self.toasts.is_empty();
        let tick = if busy {
            iced::time::every(Duration::from_millis(500)).map(Message::Tick)
        } else {
            Subscription::none()
        };
        let follow = if self.route == Route::Section(Section::Logs) {
            iced::time::every(Duration::from_secs(1))
                .map(|_| Message::Page(pages::Message::follow_logs()))
        } else {
            Subscription::none()
        };
        let poll = self
            .pages
            .every(&self.route)
            .map_or_else(Subscription::none, |every| {
                iced::time::every(every).map(|_| Message::Poll)
            });
        // Nobody sees it in a window that is not looked at
        let hosted = if cfg!(feature = "server") && self.focused && self.env.fixed.is_none() {
            iced::time::every(HOSTED).map(|_| Message::LookHosted)
        } else {
            Subscription::none()
        };
        // Nothing moves when it is off, unwanted or not looked at
        let prefs = &self.env.prefs;
        let moves = prefs.effect != Backdrop::Off && !prefs.reduced_motion && self.focused;
        let frames = if moves {
            iced::time::every(FRAME).map(|_| Message::Frame)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            frames,
            hosted,
            tick,
            follow,
            poll,
            window::close_requests().map(|_| Message::CloseAsked),
            window::resize_events().map(|(_, size)| Message::Resized(size)),
            iced::system::theme_changes().map(Message::System),
            iced::event::listen_with(listen),
        ])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Page(message) => {
                let effect = self.pages.update(message, &self.env);
                return self.run(effect);
            }
            Message::Go(route) => return self.go(route),
            Message::Back => {
                if let Some(route) = self.history.pop() {
                    self.leave_page();
                    self.route = route;
                    return self.open();
                }
            }
            Message::Task(ended) => return self.task_ended(ended),
            Message::Game(event) => return self.game(event),
            Message::Image(loaded) => self.env.images.accept(loaded),
            Message::Failed(text) => self.toast(Toast::new(Kind::Error, text)),
            Message::Nothing => {}
            Message::Frame => self.clock += FRAME.as_secs_f32(),
            Message::Focused(focused) => {
                self.focused = focused;
                if focused {
                    return self.look_hosted();
                }
            }
            Message::LookHosted => return self.look_hosted(),
            Message::Hosted(servers) => {
                self.looking = false;
                self.hosted = servers;
            }
            Message::Picture(path, loaded) => {
                if path == self.env.prefs.picture {
                    match loaded {
                        Ok(picture) => self.picture = picture,
                        Err(e) => {
                            self.picture = None;
                            self.toast(Toast::new(Kind::Warning, e));
                        }
                    }
                }
            }
            Message::Tick(now) => {
                self.env.now = now;
                self.env.tasks.look(now);
                self.toasts.retain(|toast| toast.until > now);
            }
            Message::Poll => {
                let effect = self.pages.poll(&self.route, &self.env);
                return self.run(effect);
            }
            Message::Resized(size) => {
                self.env.ui.window = size;
            }
            Message::System(mode) => {
                // Without a word from the system it is dark
                self.system_dark = mode != iced::theme::Mode::Light;
                self.restyle();
            }
            Message::Key(key, modifiers) => return self.key(&key, modifiers),
            Message::DismissToast(id) => self.toasts.retain(|toast| toast.id != id),
            Message::Tray(open) => self.tray = open,
            Message::AccountMenu(open) => {
                self.account_menu = open;
                if open {
                    return self.load_accounts();
                }
            }
            Message::Accounts(accounts, default) => {
                (self.accounts, self.default_account) = (accounts, default);
            }
            Message::Account(username, kind) => {
                self.account_menu = false;
                self.default_account = Some(username.clone());
                return background(move || {
                    let account = DefaultAccount::Profile { kind, username };
                    set_default_account(&account).map_err(crate::shared::error)
                });
            }
            Message::Palette => {
                self.tray = false;
                self.palette = Some(Palette::default());
                return palette::open(&self.env);
            }
            Message::PaletteTyped(text) => {
                if let Some(palette) = &mut self.palette {
                    return palette.typed(text);
                }
            }
            Message::PaletteFound(found) => {
                if let Some(palette) = &mut self.palette {
                    palette.found(found);
                }
            }
            Message::PaletteChosen => {
                let pick = self.palette.as_ref().and_then(|p| p.chosen(&self.env));
                if let Some(pick) = pick {
                    return self.update(Message::PalettePicked(pick));
                }
            }
            Message::PalettePicked(pick) => {
                self.palette = None;
                return match pick {
                    Pick::Go(route) => self.go(route),
                    Pick::Set(change) => self.set(change),
                };
            }
            Message::PaletteClosed => self.palette = None,
            Message::StopTask(id) => return self.stop_task(id),
            Message::DismissTask(id) => self.env.tasks.dismiss(id),
            Message::ClearTasks => self.env.tasks.clear_ended(),
            Message::Typed(text) => self.typed = text,
            Message::Yes => return self.yes(),
            Message::No => self.confirm = None,
            Message::CloseAsked => return self.close_asked(),
        }
        Task::none()
    }

    /// Makes the colours and sizes anew after a change of what they come from.
    fn restyle(&mut self) {
        let prefs = &self.env.prefs;
        let dark = match prefs.mode {
            Mode::Dark => true,
            Mode::Light => false,
            Mode::System => self.system_dark,
        };
        let chosen = self.env.themes.named(&prefs.theme);
        let theme = self.preview.as_ref().unwrap_or(chosen);
        self.env.ui = Ui::new(prefs, theme, dark, self.env.ui.window);
        super::lang::set(&prefs.language);
    }

    fn open(&mut self) -> Task<Message> {
        self.tray = false;
        self.account_menu = false;
        let effect = self.pages.open(&self.route, &self.env);
        let top = iced::widget::operation::snap_to(
            iced::widget::Id::new(super::shell::PAGE),
            iced::widget::scrollable::RelativeOffset::START,
        );
        Task::batch([top, self.run(effect)])
    }

    fn go(&mut self, route: Route) -> Task<Message> {
        if route != self.route {
            self.leave_page();
            self.history.push(std::mem::replace(&mut self.route, route));
            let extra = self.history.len().saturating_sub(HISTORY);
            self.history.drain(..extra);
        }
        self.open()
    }

    /// What only counted for the page shown ends.
    fn leave_page(&mut self) {
        self.pages.close(&self.route);
        // Its yes would go to what the page shows next: another instance, for example
        self.confirm
            .take_if(|confirm| matches!(confirm.yes, Answer::Page(_)));
        if self.preview.take().is_some() {
            self.restyle();
        }
    }

    fn toast(&mut self, toast: Toast) {
        let seconds = match toast.kind {
            Kind::Info | Kind::Success => 5,
            Kind::Warning | Kind::Error => 12,
        };
        self.last_toast += 1;
        self.toasts.push(Shown {
            id: self.last_toast,
            toast,
            until: Instant::now() + Duration::from_secs(seconds),
        });
        let extra = self.toasts.len().saturating_sub(4);
        self.toasts.drain(..extra);
    }

    /// Does what a page asks for.
    fn run(&mut self, effect: Effect<pages::Message>) -> Task<Message> {
        let mut tasks = Vec::new();
        for one in effect.0 {
            tasks.push(match one {
                Do::Run(task) => task.map(Message::Page),
                Do::Go(route) => self.go(route),
                Do::Toast(toast) => {
                    self.toast(toast);
                    Task::none()
                }
                Do::Confirm(ask) => self.ask(ask.map(|m| Answer::Page(Box::new(m)))),
                Do::Start(job) => {
                    self.env.tasks.add(job);
                    self.env.tasks.next().map(Message::Task)
                }
                Do::Play(spec) => self.play(spec),
                Do::StopGame(key) => self.ask_stop(key),
                Do::StopTask(id) => self.stop_task(id),
                Do::DismissTask(id) => {
                    self.env.tasks.dismiss(id);
                    Task::none()
                }
                Do::Set(change) => self.set(change),
                Do::Preview(theme) => {
                    self.preview = theme.map(|theme| *theme);
                    self.restyle();
                    Task::none()
                }
                Do::Themes(themes) => {
                    self.env.themes = *themes;
                    self.restyle();
                    Task::none()
                }
                Do::Prefs(prefs) => {
                    self.resize(prefs.scale);
                    self.env.prefs = *prefs;
                    self.restyle();
                    self.load_picture()
                }
                Do::Offline(on) => {
                    self.env.offline = on;
                    let file = self.env.dir.join("tui.json");
                    background(move || {
                        crate::shared::config::update_at(&file, |config| {
                            config["offline"] = serde_json::json!(on);
                        })
                    })
                }
                Do::Image(source) => self.env.images.load(source).map(Message::Image),
                Do::Open(path) => background(move || {
                    // A folder that nothing was put into yet: the one above it
                    let web = path.to_str().is_some_and(|p| p.contains("://"));
                    let there = path.ancestors().find(|p| web || p.exists());
                    crate::shared::open(there.unwrap_or(&path))
                }),
                Do::ForgetImages => {
                    self.env.images.forget_files();
                    Task::none()
                }
                Do::PreviewPref(change) => {
                    self.env.prefs.apply(change);
                    self.restyle();
                    Task::none()
                }
            });
        }
        Task::batch(tasks)
    }

    fn set(&mut self, change: Change) -> Task<Message> {
        self.env.store.put(&change);
        let picture = matches!(change, Change::Picture(_));
        let scale = self.env.prefs.scale;
        self.env.prefs.apply(change);
        let new = self.env.prefs.scale;
        self.env.prefs.scale = scale;
        self.resize(new);
        self.env.prefs.scale = new;
        self.restyle();
        let store = self.env.store.clone();
        let write = background(move || store.write().map_err(|e| strings::prefs_not_saved(&e)));
        if picture {
            return Task::batch([write, self.load_picture()]);
        }
        write
    }

    /// The window stays, so with another scale there is more or less room in it.
    fn resize(&mut self, scale: f32) {
        let ratio = self.env.prefs.scale / scale;
        let window = &mut self.env.ui.window;
        *window = Size::new(window.width * ratio, window.height * ratio);
    }

    /// Reads the names of the saved accounts, not in tests.
    #[cfg(feature = "server")]
    fn look_hosted(&mut self) -> Task<Message> {
        if self.looking || self.env.fixed.is_some() {
            return Task::none();
        }
        self.looking = true;
        Task::future(async {
            let read = tokio::task::spawn_blocking(pages::active_servers);
            Message::Hosted(read.await.unwrap_or_default())
        })
    }

    #[cfg(not(feature = "server"))]
    fn look_hosted(&mut self) -> Task<Message> {
        Task::none()
    }

    fn load_accounts(&self) -> Task<Message> {
        if self.env.fixed.is_some() {
            return Task::none();
        }
        Task::future(async {
            let read = tokio::task::spawn_blocking(|| {
                let kinds = [ProfileKind::Ms, ProfileKind::Ely].into_iter();
                let accounts = kinds
                    .flat_map(|kind| {
                        let names = list_profiles(kind).unwrap_or_default();
                        names.into_iter().map(move |name| (name, kind))
                    })
                    .collect();
                let default = default_account().unwrap_or_default().map(|one| match one {
                    DefaultAccount::Profile { username, .. }
                    | DefaultAccount::Offline { username } => username,
                });
                (accounts, default)
            });
            let (accounts, default) = read.await.unwrap_or_default();
            Message::Accounts(accounts, default)
        })
    }

    /// Reads the picture behind the window in the background.
    fn load_picture(&mut self) -> Task<Message> {
        let path = self.env.prefs.picture.clone();
        if path.is_empty() {
            self.picture = None;
            return Task::none();
        }
        Task::future(async move {
            let file = path.clone();
            let read = tokio::task::spawn_blocking(move || picture(&file)).await;
            let read = read.unwrap_or_else(|_| Err(strings::internal_error().into()));
            Message::Picture(path, read)
        })
    }

    fn play(&mut self, mut spec: Spec) -> Task<Message> {
        if self.env.offline {
            spec.go_offline();
        }
        let key = spec.key.clone();
        let mut tasks = Vec::new();
        if self.quitting {
            return Task::none();
        }
        if self.env.tasks.holds(&key) {
            self.toast(Toast::new(Kind::Warning, strings::play_held()));
            return Task::none();
        }
        if !self.env.games.is_active(&key) {
            self.env.now = Instant::now();
            if let Some(job) = preparation(&spec, self.env.instances()) {
                let id = self.env.tasks.add(job);
                self.env.games.add(spec, Some(id));
                tasks.push(self.env.tasks.next().map(Message::Task));
            } else {
                self.env.games.add(spec, None);
                tasks.push(self.start_game(&key));
            }
        }
        tasks.push(self.go(Route::Game(key)));
        Task::batch(tasks)
    }

    fn start_game(&mut self, key: &str) -> Task<Message> {
        self.env.now = Instant::now();
        let events = self.env.games.start(key, self.env.now);
        events.map(Message::Game)
    }

    fn changed(&mut self, what: Changed) -> Task<Message> {
        let effect = self.pages.changed(&self.route, what, &self.env);
        self.run(effect)
    }

    /// Whether this game is what the user looks at.
    fn is_shown(&self, key: &str) -> bool {
        matches!(&self.route, Route::Game(shown) if shown == key)
    }

    fn task_ended(&mut self, ended: Ended) -> Task<Message> {
        let id = ended.0;
        let Some((entry, changes)) = self.env.tasks.ended(ended) else {
            return Task::none();
        };
        let (title, state) = (entry.title.clone(), entry.state.clone());
        // The page of the game that was prepared tells it better
        let told = {
            let mut shown = self.env.games.active();
            shown.any(|g| g.state == GameState::Preparing(id) && self.is_shown(&g.spec.key))
        };
        let mut tasks = vec![];
        if !self.quitting {
            for key in self.env.games.prepared(id, &state) {
                tasks.push(self.start_game(&key));
            }
        } else {
            self.env.games.prepared(id, &TaskState::Stopped);
        }
        match state {
            TaskState::Done(text) if !text.is_empty() => {
                self.toast(Toast::new(Kind::Success, text));
            }
            TaskState::Failed(text) if !told => {
                self.toast(Toast::new(Kind::Error, strings::task_failed(&title, &text)));
            }
            _ => {}
        }
        tasks.push(self.changed(changes));
        tasks.push(self.env.tasks.next().map(Message::Task));
        tasks.push(self.quit_if_idle());
        Task::batch(tasks)
    }

    fn game(&mut self, event: games::Event) -> Task<Message> {
        self.env.now = Instant::now();
        let run = match &event {
            games::Event::Printed(run, _) | games::Event::Ended(run, _) => *run,
        };
        if let Some(game) = self.env.games.accept(event, self.env.now) {
            let (key, title) = (game.spec.key.clone(), game.spec.title.clone());
            if let GameState::Ended(Err(e)) = game.state.clone()
                && !self.is_shown(&key)
            {
                let text = strings::task_failed(&title, &e);
                self.toast(Toast::new(Kind::Error, text));
            }
            return Task::batch([self.changed(Changed::Library), self.quit_if_idle()]);
        }
        let Some(key) = self.env.games.key_of(run) else {
            return Task::none();
        };
        if self.is_shown(&key) {
            let effect = self.pages.printed(&self.route, &key);
            return self.run(effect);
        }
        Task::none()
    }

    fn stop_task(&mut self, id: u64) -> Task<Message> {
        self.env.tasks.stop(id);
        let stopped = |e: &super::tasks::Entry| e.state == TaskState::Stopped;
        // One that did not run yet has no end to wait for
        if self.env.tasks.get(id).is_some_and(stopped) {
            self.env.games.prepared(id, &TaskState::Stopped);
        }
        Task::none()
    }

    fn ask(&mut self, ask: Confirm<Answer>) -> Task<Message> {
        self.typed.clear();
        let types = ask.word.is_some();
        self.confirm = Some(ask);
        if types {
            iced::widget::operation::focus(iced::widget::Id::new(CONFIRM_FIELD))
        } else {
            Task::none()
        }
    }

    fn ask_stop(&mut self, key: String) -> Task<Message> {
        let Some(game) = self.env.games.get(&key) else {
            return Task::none();
        };
        match game.state {
            // Nothing is lost
            GameState::Preparing(job) => self.stop_task(job),
            GameState::Running => self.ask(Confirm {
                title: strings::stop_what(&game.spec.title),
                text: strings::stop_game().into(),
                button: strings::stop(),
                danger: true,
                word: None,
                yes: Answer::StopGame(key),
            }),
            GameState::Stopping | GameState::Ended(_) => Task::none(),
        }
    }

    fn yes(&mut self) -> Task<Message> {
        if !self.confirm.as_ref().is_some_and(|c| c.allows(&self.typed)) {
            return Task::none();
        }
        match self.confirm.take().map(|confirm| confirm.yes) {
            Some(Answer::Page(message)) => self.update(Message::Page(*message)),
            Some(Answer::StopGame(key)) => match self.env.games.stop(&key) {
                Some(job) => self.stop_task(job),
                None => Task::none(),
            },
            Some(Answer::Quit) => self.quit(),
            None => Task::none(),
        }
    }

    fn close_asked(&mut self) -> Task<Message> {
        if self.quitting {
            return Task::none();
        }
        let tasks = self.env.tasks.entries().filter(|entry| entry.active());
        let mut names: Vec<String> = tasks.map(|entry| entry.title.clone()).collect();
        let games = self.env.games.active();
        let games = games.filter(|game| !matches!(game.state, GameState::Preparing(_)));
        names.extend(games.map(|game| game.spec.title.clone()));
        if names.is_empty() && self.env.tasks.idle() {
            return self.leave();
        }
        self.ask(Confirm {
            title: strings::quit().into(),
            text: strings::quit_text(&names),
            button: strings::quit_button(),
            danger: true,
            word: None,
            yes: Answer::Quit,
        })
    }

    fn quit(&mut self) -> Task<Message> {
        self.quitting = true;
        self.env.tasks.stop_all();
        let keys: Vec<String> = self
            .env
            .games
            .active()
            .map(|game| game.spec.key.clone())
            .collect();
        for key in keys {
            if let Some(job) = self.env.games.stop(&key) {
                self.env.games.prepared(job, &TaskState::Stopped);
            }
        }
        self.quit_if_idle()
    }

    fn quit_if_idle(&mut self) -> Task<Message> {
        if self.quitting && self.env.tasks.idle() && self.env.games.active().next().is_none() {
            return self.leave();
        }
        Task::none()
    }

    /// Closes the window, after the preferences are on the disk.
    fn leave(&mut self) -> Task<Message> {
        self.quitting = true;
        let store = self.env.store.clone();
        background(move || store.write()).then(|_| iced::exit())
    }

    fn key(&mut self, key: &Key, modifiers: Modifiers) -> Task<Message> {
        if self.quitting {
            return Task::none();
        }
        let named = |name| *key == Key::Named(name);
        if let Some(confirm) = &self.confirm {
            if named(Named::Escape) {
                return self.update(Message::No);
            }
            if named(Named::Enter) && !confirm.danger {
                return self.update(Message::Yes);
            }
            return Task::none();
        }
        if let Some(palette) = &mut self.palette {
            if named(Named::Escape) {
                self.palette = None;
            } else if named(Named::ArrowDown) || named(Named::ArrowUp) {
                return palette.step(named(Named::ArrowDown), &self.env);
            }
            return Task::none();
        }
        let close = self.pages.dialog(&self.route, &self.env).map(|d| d.close);
        if let Some(close) = close {
            if named(Named::Escape) {
                return self.update(Message::Page(close));
            }
            return Task::none();
        }
        if named(Named::ArrowLeft) && modifiers == Modifiers::ALT {
            return self.update(Message::Back);
        }
        if modifiers.command() && *key == Key::Character("k".into()) {
            return self.update(Message::Palette);
        }
        if !(modifiers.is_empty() || modifiers == Modifiers::SHIFT) {
            return Task::none();
        }
        if let Key::Character(c) = key
            && let Ok(number @ 1..) = c.parse::<usize>()
        {
            let section = self.env.prefs.sections().nth(number - 1);
            return section.map_or_else(Task::none, |s| self.go(Route::Section(s)));
        }
        let effect = self.pages.key(&self.route, key, &self.env);
        self.run(effect)
    }
}

/// Short work outside of the thread of the window. Tells only when it fails.
fn background(work: impl FnOnce() -> Outcome<()> + Send + 'static) -> Task<Message> {
    Task::future(async move {
        match tokio::task::spawn_blocking(work).await {
            Ok(Ok(())) => Message::Nothing,
            Ok(Err(e)) => Message::Failed(clean(&e)),
            Err(_) => Message::Failed(strings::internal_error().into()),
        }
    })
}

/// Between two pictures of an effect: 24 a second.
const FRAME: Duration = Duration::from_millis(42);
/// The largest file of a picture behind the window, and its longest side kept.
const PICTURE: u64 = 32 * 1024 * 1024;
const PICTURE_SIDE: u32 = 1920;

fn picture(path: &str) -> Outcome<Option<iced::widget::image::Handle>> {
    let failed = || strings::appearance::not_a_picture(&clean(path));
    let file = musutils::fs::expand(path);
    let fits = std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= PICTURE);
    let bytes = fits
        .then(|| std::fs::read(&file).ok())
        .flatten()
        .ok_or_else(failed)?;
    let mut picture = crate::shared::images::decode(&bytes).ok_or_else(failed)?;
    if picture.width().max(picture.height()) > PICTURE_SIDE {
        picture = picture.thumbnail(PICTURE_SIDE, PICTURE_SIDE);
    }
    let picture = picture.into_rgba8();
    let (width, height) = picture.dimensions();
    Ok(Some(iced::widget::image::Handle::from_rgba(
        width,
        height,
        picture.into_raw(),
    )))
}

fn listen(event: iced::Event, status: iced::event::Status, _: window::Id) -> Option<Message> {
    let ignored = status == iced::event::Status::Ignored;
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            ..
        }) => {
            // A field keeps Escape to itself, but it closes the dialog around it
            let palette = modifiers.command() && key.to_latin(physical_key) == Some('k');
            if !ignored && key != Key::Named(Named::Escape) && !palette {
                return None;
            }
            // Shortcuts are where they are on a Latin keyboard
            let key = match key.to_latin(physical_key) {
                Some(c) => Key::Character(c.to_string().into()),
                None => key,
            };
            Some(Message::Key(key, modifiers))
        }
        iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Back)) => Some(Message::Back),
        iced::Event::Window(window::Event::FileDropped(path)) => {
            let path = path.to_str()?.to_string();
            Some(Message::Go(Route::ImportFile(path)))
        }
        iced::Event::Window(window::Event::Focused) => Some(Message::Focused(true)),
        iced::Event::Window(window::Event::Unfocused) => Some(Message::Focused(false)),
        _ => None,
    }
}
