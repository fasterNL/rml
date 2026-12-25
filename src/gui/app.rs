//! The state of the window, and everything that happens in it.

use std::time::{Duration, Instant};

use iced::keyboard::{Key, Modifiers, key::Named};
use iced::{Size, Subscription, Task, keyboard, mouse, window};
use rmlib::extra::instances::Instances;

use super::effect::{Do, Effect};
use super::games::{self, Games, Spec, State as GameState, preparation};
use super::images::{Images, Loaded};
use super::pages::{self, Env, Pages};
use super::prefs::{Change, Mode, Store};
use super::route::{Route, Section};
use super::strings;
use super::tasks::{Changed, Ended, Queue, State as TaskState};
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
    /// Instead of the configured instances, in tests.
    pub instances: Option<Instances>,
}

impl Services {
    pub fn of_user() -> Self {
        let dir = musutils::fs::config::config_dir("rml");
        Self {
            store: Store::at(dir.join("gui.json")),
            themes: Themes::load(&dir.join("themes")),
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
    store: Store,
    themes: Themes,
    /// The system wants a dark window.
    system_dark: bool,
    pub toasts: Vec<Shown>,
    last_toast: u64,
    pub confirm: Option<Confirm<Answer>>,
    /// What is typed to confirm.
    pub typed: String,
    pub tray: bool,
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
    Page(pages::Message),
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
    Resized(Size),
    System(iced::theme::Mode),
    Key(Key, Modifiers),
    DismissToast(u64),
    Tray(bool),
    StopTask(u64),
    DismissTask(u64),
    ClearTasks,
    Typed(String),
    Yes,
    No,
    CloseAsked,
}

/// Steps kept for Back.
const HISTORY: usize = 50;

impl App {
    pub fn new(services: Services, start: Section) -> (Self, Task<Message>) {
        let Services {
            store,
            themes,
            instances,
        } = services;
        let (prefs, problem) = store.load();
        let ui = Ui::new(&prefs, themes.named(&prefs.theme), true, SIZE);
        let mut app = Self {
            pages: Pages::default(),
            env: Env {
                ui,
                prefs,
                images: Images::default(),
                tasks: Queue::default(),
                games: Games::default(),
                now: Instant::now(),
                fixed: instances,
            },
            route: Route::Section(start),
            history: Vec::new(),
            store,
            themes,
            system_dark: true,
            toasts: Vec::new(),
            last_toast: 0,
            confirm: None,
            typed: String::new(),
            tray: false,
            quitting: false,
        };
        app.restyle();
        let broken: Vec<String> = app
            .themes
            .problems
            .iter()
            .map(|path| strings::theme_broken(path))
            .collect();
        for problem in problem.into_iter().chain(broken) {
            app.toast(Toast::new(Kind::Warning, problem));
        }
        let page = app.open();
        let system = iced::system::theme().map(Message::System);
        (app, Task::batch([page, system]))
    }

    pub fn title(&self) -> String {
        strings::APP.into()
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
        Subscription::batch([
            tick,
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
                    self.route = route;
                    return self.open();
                }
            }
            Message::Task(ended) => return self.task_ended(ended),
            Message::Game(event) => return self.game(event),
            Message::Image(loaded) => self.env.images.accept(loaded),
            Message::Failed(text) => self.toast(Toast::new(Kind::Error, text)),
            Message::Nothing => {}
            Message::Tick(now) => {
                self.env.now = now;
                self.env.tasks.look(now);
                self.toasts.retain(|toast| toast.until > now);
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
        let theme = self.themes.named(&prefs.theme);
        self.env.ui = Ui::new(prefs, theme, dark, self.env.ui.window);
    }

    fn open(&mut self) -> Task<Message> {
        self.tray = false;
        let effect = self.pages.open(&self.route, &self.env);
        let top = iced::widget::operation::snap_to(
            iced::widget::Id::new(super::shell::PAGE),
            iced::widget::scrollable::RelativeOffset::START,
        );
        Task::batch([top, self.run(effect)])
    }

    fn go(&mut self, route: Route) -> Task<Message> {
        if route != self.route {
            self.history.push(std::mem::replace(&mut self.route, route));
            let extra = self.history.len().saturating_sub(HISTORY);
            self.history.drain(..extra);
        }
        self.open()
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
                Do::Confirm(ask) => self.ask(ask.map(Answer::Page)),
                Do::Start(job) => {
                    self.env.tasks.add(job);
                    self.env.tasks.next().map(Message::Task)
                }
                Do::Play(spec) => self.play(spec),
                Do::StopGame(key) => self.ask_stop(key),
                Do::Set(change) => self.set(change),
                Do::Image(source) => self.env.images.load(source).map(Message::Image),
                Do::Open(path) => background(move || crate::shared::open(&path)),
                Do::ForgetImages => {
                    self.env.images.forget_files();
                    Task::none()
                }
            });
        }
        Task::batch(tasks)
    }

    fn set(&mut self, change: Change) -> Task<Message> {
        self.store.put(&change);
        let scale = self.env.prefs.scale;
        self.env.prefs.apply(change);
        // The window stays, so there is more or less room in it
        let ratio = scale / self.env.prefs.scale;
        let window = &mut self.env.ui.window;
        *window = Size::new(window.width * ratio, window.height * ratio);
        self.restyle();
        let store = self.store.clone();
        background(move || store.write().map_err(|e| strings::prefs_not_saved(&e)))
    }

    fn play(&mut self, spec: Spec) -> Task<Message> {
        let key = spec.key.clone();
        let mut tasks = Vec::new();
        if self.quitting {
            return Task::none();
        }
        if self.env.tasks.holds(&key) {
            self.toast(Toast::new(Kind::Warning, strings::PLAY_HELD));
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
                text: strings::STOP_GAME.into(),
                button: strings::STOP,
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
            Some(Answer::Page(message)) => self.update(Message::Page(message)),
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
            title: strings::QUIT.into(),
            text: strings::quit_text(&names),
            button: strings::QUIT_BUTTON,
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
        let store = self.store.clone();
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
            Err(_) => Message::Failed(strings::INTERNAL_ERROR.into()),
        }
    })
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
            if !ignored && key != Key::Named(Named::Escape) {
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
        _ => None,
    }
}
