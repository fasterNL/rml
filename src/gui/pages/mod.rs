//! The pages, and what the application needs of each.
//!
//! A page is one file: its state, its messages, [`Page::update`] and the drawing.
//! It is entered in [`pages!`] below with the routes it shows. See `AGENTS.md`.

mod accounts;
mod appearance;
mod clean;
mod commands;
mod curseforge;
#[cfg(feature = "discord")]
mod discord;
mod game;
mod home;
mod hosting;
mod instance;
mod instance_import;
mod instance_new;
mod launch;
mod library;
mod logs;
mod modrinth;
mod project;
mod settings;
mod skins;
mod target;
mod versions;
mod welcome;

use std::time::Instant;

#[cfg(feature = "server")]
pub use home::active_servers;
pub use home::{OwnServer, ServerWord};
pub use hosting::{from_instance, names as server_names, of as servers_of};
pub use welcome::first_run;

/// Asks the page of this server to import a world.
pub fn import_world(server: String, path: String) -> Message {
    let ask = hosting::manage::Message::AskImport(server, path);
    Message::Server(hosting::server::Message::Manage(ask))
}

use iced::keyboard::Key;
use rmlib::extra::instances::Instances;

use super::effect::Effect;
use super::games::Games;
use super::images::Images;
use super::prefs::{Prefs, Store};
use super::route::{Route, Section};
use super::tasks::{Changed, Queue};
use super::theme::Ui;
use super::theme::files::Themes;
use super::widgets::Element;
use super::widgets::dialog::Dialog;
use crate::shared::curseforge::Site;
use crate::shared::{Outcome, error};

/// What pages can look at. Only the application changes it.
pub struct Env {
    pub ui: Ui,
    pub prefs: Prefs,
    pub store: Store,
    pub themes: Themes,
    pub images: Images,
    /// The configuration directory of rml.
    pub dir: std::path::PathBuf,
    /// Nothing is fetched when a game starts.
    pub offline: bool,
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

impl Message {
    /// The logs are followed while their page is shown.
    pub fn follow_logs() -> Self {
        Self::Logs(logs::Message::Tick)
    }
}

impl Env {
    pub fn downloads(&self) -> std::path::PathBuf {
        // Pages ask while they draw, and on Linux a file is read for it
        static USUAL: std::sync::LazyLock<std::path::PathBuf> =
            std::sync::LazyLock::new(rmlib::extra::curseforge::downloads_dir);
        match self.sandbox() {
            Some(dir) => dir.join("Downloads"),
            None => USUAL.clone(),
        }
    }

    /// A folder that is not there would fail the whole plan.
    fn searched(&self, looked: bool) -> Option<std::path::PathBuf> {
        looked.then(|| self.downloads()).filter(|dir| dir.is_dir())
    }

    /// In tests: the directory that stands in for everything of the user.
    pub fn sandbox(&self) -> Option<std::path::PathBuf> {
        let root = self.fixed.as_ref()?.root();
        root.parent().map(std::path::Path::to_path_buf)
    }

    /// Saved accounts: `None` is the configured directory.
    pub fn auth(&self) -> Option<std::path::PathBuf> {
        self.sandbox().map(|dir| dir.join("auth"))
    }
}

/// Short work on files in the background, ending in a message.
pub fn blocking<T: Send + 'static, M: Send + 'static>(
    work: impl FnOnce() -> Outcome<T> + Send + 'static,
    done: impl FnOnce(Outcome<T>) -> M + Send + 'static,
) -> Effect<M> {
    super::effect::Do::Run(iced::Task::future(async move {
        let result = tokio::task::spawn_blocking(work).await;
        done(result.unwrap_or_else(|_| Err(super::strings::internal_error().into())))
    }))
    .into()
}

/// A choice of an account of the skin site, or of none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteChoice(pub Option<String>);

impl std::fmt::Display for SiteChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            Some(name) => f.write_str(&super::strings::site_name(name)),
            None => f.write_str(super::strings::accounts::no_site()),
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

    /// The user goes elsewhere: what only counts for the page shown can end.
    fn close(&mut self) {}

    /// How often [`Page::poll`] is wanted while the page is shown.
    fn every(&self) -> Option<std::time::Duration> {
        None
    }

    /// Look again at what changes by itself.
    fn poll(&mut self, _env: &Env) -> Effect<Self::Message> {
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
    ($($(#[$when:meta])* $name:ident($field:ident: $page:ty) = $route:pat,)+) => {
        /// A message to one of the pages.
        #[derive(Clone, Debug)]
        pub enum Message {
            $($(#[$when])* $name(<$page as Page>::Message)),+
        }

        #[derive(Default)]
        pub struct Pages {
            $($(#[$when])* $field: $page),+
        }

        impl Pages {
            pub fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
                match route {
                    $($(#[$when])* $route => self.$field.open(route, env).map(Message::$name)),+
                }
            }

            pub fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
                match message {
                    $($(#[$when])* Message::$name(m) => self.$field.update(m, env).map(Message::$name)),+
                }
            }

            pub fn changed(&mut self, route: &Route, what: Changed, env: &Env) -> Effect<Message> {
                match route {
                    $($(#[$when])* $route => self.$field.changed(what, env).map(Message::$name)),+
                }
            }

            pub fn close(&mut self, route: &Route) {
                match route {
                    $($(#[$when])* $route => self.$field.close()),+
                }
            }

            pub fn printed(&mut self, route: &Route, key: &str) -> Effect<Message> {
                match route {
                    $($(#[$when])* $route => self.$field.printed(key).map(Message::$name)),+
                }
            }

            pub fn every(&self, route: &Route) -> Option<std::time::Duration> {
                match route {
                    $($(#[$when])* $route => self.$field.every()),+
                }
            }

            pub fn poll(&mut self, route: &Route, env: &Env) -> Effect<Message> {
                match route {
                    $($(#[$when])* $route => self.$field.poll(env).map(Message::$name)),+
                }
            }

            pub fn key(&mut self, route: &Route, key: &Key, env: &Env) -> Effect<Message> {
                match route {
                    $($(#[$when])* $route => self.$field.key(key, env).map(Message::$name)),+
                }
            }

            pub fn header<'a>(&'a self, route: &Route, env: &'a Env) -> Header<'a, Message> {
                match route {
                    $($(#[$when])* $route => self.$field.header(env).map(Message::$name)),+
                }
            }

            pub fn view<'a>(&'a self, route: &Route, env: &'a Env) -> Element<'a, Message> {
                match route {
                    $($(#[$when])* $route => self.$field.view(env).map(Message::$name)),+
                }
            }

            pub fn dialog<'a>(
                &'a self,
                route: &Route,
                env: &'a Env,
            ) -> Option<Dialog<'a, Message>> {
                match route {
                    $($(#[$when])* $route => Some(self.$field.dialog(env)?.map(Message::$name))),+
                }
            }
        }
    };
}

// The first line that fits a route shows it, so the last one stays at the end
pages! {
    Library(library: library::Library) = Route::Section(Section::Library),
    Game(game: game::GamePage) = Route::Game(_),
    Home(home: home::Home) = Route::Section(Section::Home),
    InstanceNew(instance_new: instance_new::InstanceNew) =
        Route::InstanceNew | Route::InstanceOf(_),
    InstanceImport(instance_import: instance_import::InstanceImport) =
        Route::InstanceImport | Route::ImportFile(_),
    Launch(launch: launch::Launch) = Route::Launch(_),
    Instance(instance: instance::InstancePage) = Route::Instance { .. },
    Modrinth(modrinth: modrinth::Modrinth) = Route::Section(Section::Modrinth) | Route::Find { .. },
    Project(project: project::ProjectPage) = Route::Project { .. },
    Versions(versions: versions::Versions) = Route::Section(Section::Versions),
    Accounts(accounts: accounts::Accounts) =
        Route::Section(Section::Accounts) | Route::AddAccount,
    Skins(skins: skins::Skins) = Route::Section(Section::Skins) | Route::SkinsOf(_),
    Logs(logs: logs::Logs) = Route::Section(Section::Logs),
    Clean(clean: clean::Clean) = Route::Section(Section::Clean),
    Welcome(welcome: welcome::Welcome) = Route::Welcome,
    Servers(servers: hosting::list::Servers) = Route::Section(Section::Servers),
    Server(server: hosting::server::ServerPage) = Route::Server { .. },
    ServerNew(server_new: hosting::new::ServerNew) = Route::ServerNew | Route::ServerFrom(_),
    Settings(settings: settings::Settings) = Route::Section(Section::Settings),
    #[cfg(feature = "discord")]
    Discord(discord: discord::Discord) = Route::Discord,
    Commands(commands: commands::Commands) = Route::Section(Section::Commands),
    Appearance(appearance: appearance::Appearance) = Route::Section(Section::Appearance),
}

impl Pages {
    /// The site that the navigation opens: that of the project shown, or the one
    /// chosen last in the search.
    pub fn site(&self, route: &Route) -> Site {
        match route {
            Route::Project { site, .. } => *site,
            _ => self.modrinth.site(),
        }
    }

    pub fn turn_to(&mut self, site: Site) {
        self.modrinth.turn_to(site);
    }
}

/// Whether the user typed a full path or one from the home directory. Asked of the
/// text: `expand` would take any other from the directory the window was started in.
fn is_full(text: &str) -> bool {
    let path = std::path::Path::new(text.trim());
    path.is_absolute() || path.starts_with("~")
}

/// For the tests of the whole interface.
#[cfg(test)]
pub mod testing {
    pub use super::appearance::Message as AppearanceMessage;
    pub use super::commands::Message as CommandsMessage;
    pub use super::curseforge::no_key;
    pub use super::hosting::testing::*;
    pub use super::instance::testing::*;
    pub use super::library::{Library, Loader as LibraryLoader, Message as LibraryMessage};
    pub use super::modrinth::{Message as FindMessage, Modrinth};
    pub use super::project::{Message as ProjectMessage, ProjectPage, Tab as ProjectTab};
    pub use super::target::Target;
    pub use super::versions::{Message as VersionsMessage, Tab as VersionsTab, Versions};

    pub use super::home::{Message as HomeMessage, OwnServer, Project, ServerWord, Update};
    pub use super::instance_import::Message as ImportMessage;
    pub use super::instance_new::Account as SavedAccount;
    pub use super::instance_new::{Message as NewMessage, Start as NewStart, Step, Version};
    pub use super::launch::{
        Account as LaunchAccount, Field, Message as LaunchMessage, Start as LaunchStart,
    };
    pub use super::settings::Message as SettingsPageMessage;

    impl super::Pages {
        pub fn servers_unset(&self) -> Vec<String> {
            self.servers.unset_names()
        }

        pub fn server_new(&mut self) -> &mut super::hosting::new::ServerNew {
            &mut self.server_new
        }

        pub fn server(&mut self) -> &mut ServerPage {
            &mut self.server
        }

        pub fn modrinth(&mut self) -> &mut Modrinth {
            &mut self.modrinth
        }

        pub fn project(&mut self) -> &mut ProjectPage {
            &mut self.project
        }

        pub fn versions(&mut self) -> &mut Versions {
            &mut self.versions
        }

        pub fn library(&mut self) -> &mut Library {
            &mut self.library
        }

        pub fn home(&self) -> Vec<String> {
            self.home.names()
        }

        /// The step of the new instance and what its name would be.
        pub fn new_instance(&self) -> (Step, String) {
            self.instance_new.shown_step()
        }

        /// What the import page would make and did make.
        pub fn import(&self) -> (String, Option<String>) {
            self.instance_import.state()
        }

        pub fn import_waits(&self) -> Vec<String> {
            self.instance_import.waits()
        }

        pub fn instance(&mut self) -> &mut InstancePage {
            &mut self.instance
        }
    }
}

/// For the tests of the pages of accounts, skins, logs, cleaning and first run.
#[cfg(test)]
pub mod testing_rest {
    pub use super::accounts::{Entry, Loaded as AccountsLoaded, Message as AccountsMessage};
    pub use super::clean::{Item as CleanItem, Plan};
    pub use super::logs::{Cause, Tab as LogsTab, Verdict};
    pub use super::skins::Detail as SkinDetail;
    pub use super::welcome::{Loader as WelcomeLoader, Message as WelcomeMessage};

    impl super::Pages {
        pub fn accounts(&mut self) -> &mut super::accounts::Accounts {
            &mut self.accounts
        }

        pub fn logs(&mut self) -> &mut super::logs::Logs {
            &mut self.logs
        }

        pub fn clean(&mut self) -> &mut super::clean::Clean {
            &mut self.clean
        }

        pub fn skins(&mut self) -> &mut super::skins::Skins {
            &mut self.skins
        }
    }
}

#[cfg(all(test, feature = "discord"))]
pub mod testing_discord {
    pub use super::discord::Message as DiscordMessage;
    pub use super::discord::part::Message as PartMessage;
    pub use super::settings::Message as SettingsMessage;

    impl super::Pages {
        pub fn discord(&mut self) -> &mut super::discord::Discord {
            &mut self.discord
        }

        pub fn settings_discord(&mut self) -> &mut super::discord::part::Part {
            self.settings.discord()
        }
    }
}
