//! The pages, and what the application needs of each.
//!
//! A page is one file: its state, its messages, [`Page::update`] and the drawing.
//! It is entered in [`pages!`] below with the routes it shows. See `AGENTS.md`.

mod game;
mod library;
mod soon;

use std::time::Instant;

use iced::keyboard::Key;
use rmlib::extra::instances::Instances;

use super::effect::Effect;
use super::games::Games;
use super::images::Images;
use super::prefs::Prefs;
use super::route::{Route, Section};
use super::tasks::{Changed, Queue};
use super::theme::Ui;
use super::widgets::Element;
use super::widgets::dialog::Dialog;
use crate::shared::{Outcome, error};

/// What pages can look at. Only the application changes it.
pub struct Env {
    pub ui: Ui,
    pub prefs: Prefs,
    pub images: Images,
    pub tasks: Queue,
    pub games: Games,
    pub now: Instant,
    /// Instead of those of the configuration, in tests.
    pub fixed: Option<Instances>,
}

impl Env {
    /// Finds the instances as configured now; to be called in the background.
    pub fn instances(&self) -> impl FnOnce() -> Outcome<Instances> + Send + 'static {
        let fixed = self.fixed.clone();
        move || match fixed {
            Some(instances) => Ok(instances),
            None => Instances::load().map_err(error),
        }
    }
}

/// The top of a page. It stays while the page scrolls.
pub struct Header<'a, M> {
    pub title: String,
    pub subtitle: String,
    /// Where the page is: names and what they lead to.
    pub crumbs: Vec<(String, Route)>,
    /// A picture before the title.
    pub lead: Option<Element<'a, M>>,
    pub actions: Vec<Element<'a, M>>,
    pub tabs: Option<Element<'a, M>>,
    pub toolbar: Option<Element<'a, M>>,
    /// The page does not scroll: something in it takes the height that is left.
    pub fill: bool,
}

impl<'a, M: 'a> Header<'a, M> {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: String::new(),
            crumbs: Vec::new(),
            lead: None,
            actions: Vec::new(),
            tabs: None,
            toolbar: None,
            fill: false,
        }
    }

    fn map<N: 'a>(self, f: impl Fn(M) -> N + Clone + 'a) -> Header<'a, N> {
        let map = |e: Element<'a, M>| e.map(f.clone());
        Header {
            title: self.title,
            subtitle: self.subtitle,
            crumbs: self.crumbs,
            lead: self.lead.map(map),
            actions: self.actions.into_iter().map(map).collect(),
            tabs: self.tabs.map(map),
            toolbar: self.toolbar.map(map),
            fill: self.fill,
        }
    }
}

pub trait Page: Default {
    type Message: Clone + std::fmt::Debug + Send + 'static;

    /// The user came to `route`. What was loaded before may be old: load it again,
    /// and show the old until it is there.
    fn open(&mut self, route: &Route, env: &Env) -> Effect<Self::Message>;

    fn update(&mut self, message: Self::Message, env: &Env) -> Effect<Self::Message>;

    /// A job changed something while the page is shown.
    fn changed(&mut self, _what: Changed, _env: &Env) -> Effect<Self::Message> {
        Effect::none()
    }

    /// The game with this key printed something while the page is shown.
    fn printed(&mut self, _key: &str) -> Effect<Self::Message> {
        Effect::none()
    }

    /// A key that no field took.
    fn key(&mut self, _key: &Key, _env: &Env) -> Effect<Self::Message> {
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Self::Message>;

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Self::Message>;

    /// Shown over the window as long as there is one.
    fn dialog<'a>(&'a self, _env: &'a Env) -> Option<Dialog<'a, Self::Message>> {
        None
    }
}

macro_rules! pages {
    ($($name:ident($field:ident: $page:ty) = $route:pat,)+) => {
        /// A message to one of the pages.
        #[derive(Clone, Debug)]
        pub enum Message {
            $($name(<$page as Page>::Message)),+
        }

        #[derive(Default)]
        pub struct Pages {
            $($field: $page),+
        }

        impl Pages {
            pub fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
                match route {
                    $($route => self.$field.open(route, env).map(Message::$name)),+
                }
            }

            pub fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
                match message {
                    $(Message::$name(m) => self.$field.update(m, env).map(Message::$name)),+
                }
            }

            pub fn changed(&mut self, route: &Route, what: Changed, env: &Env) -> Effect<Message> {
                match route {
                    $($route => self.$field.changed(what, env).map(Message::$name)),+
                }
            }

            pub fn printed(&mut self, route: &Route, key: &str) -> Effect<Message> {
                match route {
                    $($route => self.$field.printed(key).map(Message::$name)),+
                }
            }

            pub fn key(&mut self, route: &Route, key: &Key, env: &Env) -> Effect<Message> {
                match route {
                    $($route => self.$field.key(key, env).map(Message::$name)),+
                }
            }

            pub fn header<'a>(&'a self, route: &Route, env: &'a Env) -> Header<'a, Message> {
                match route {
                    $($route => self.$field.header(env).map(Message::$name)),+
                }
            }

            pub fn view<'a>(&'a self, route: &Route, env: &'a Env) -> Element<'a, Message> {
                match route {
                    $($route => self.$field.view(env).map(Message::$name)),+
                }
            }

            pub fn dialog<'a>(
                &'a self,
                route: &Route,
                env: &'a Env,
            ) -> Option<Dialog<'a, Message>> {
                match route {
                    $($route => Some(self.$field.dialog(env)?.map(Message::$name))),+
                }
            }
        }
    };
}

// The first line that fits a route shows it, so the last one stays at the end
pages! {
    Library(library: library::Library) = Route::Section(Section::Library),
    Game(game: game::GamePage) = Route::Game(_),
    Soon(soon: soon::Soon) = _,
}

/// For the tests of the whole interface.
#[cfg(test)]
pub mod testing {
    pub use super::library::{Library, Message as LibraryMessage};

    impl super::Pages {
        pub fn library(&mut self) -> &mut Library {
            &mut self.library
        }
    }
}
