//! Where in the interface one can be.

use clap::ValueEnum;

use super::icons::Icon;
use super::prefs::choice;
use super::strings;

choice!(
    /// The entries of the navigation. Their names are in the files of users.
    #[derive(ValueEnum)]
    Section {
        Home = "home",
        Library = "library",
        Modrinth = "modrinth",
        Versions = "versions",
        Servers = "servers",
        Accounts = "accounts",
        Skins = "skins",
        Logs = "logs",
        Commands = "commands",
        Clean = "clean",
        Appearance = "appearance",
        Settings = "settings",
    }
);

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => strings::NAV_HOME,
            Self::Library => strings::NAV_LIBRARY,
            Self::Modrinth => strings::NAV_MODRINTH,
            Self::Versions => strings::NAV_VERSIONS,
            Self::Servers => strings::NAV_SERVERS,
            Self::Accounts => strings::NAV_ACCOUNTS,
            Self::Skins => strings::NAV_SKINS,
            Self::Logs => strings::NAV_LOGS,
            Self::Commands => strings::NAV_COMMANDS,
            Self::Clean => strings::NAV_CLEAN,
            Self::Appearance => strings::NAV_APPEARANCE,
            Self::Settings => strings::NAV_SETTINGS,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Self::Home => Icon::Home,
            Self::Library => Icon::Library,
            Self::Modrinth => Icon::Compass,
            Self::Versions => Icon::Layers,
            Self::Servers => Icon::Server,
            Self::Accounts => Icon::User,
            Self::Skins => Icon::Shirt,
            Self::Logs => Icon::Log,
            Self::Commands => Icon::Terminal,
            Self::Clean => Icon::Broom,
            Self::Appearance => Icon::Palette,
            Self::Settings => Icon::Sliders,
        }
    }
}

/// The tabs of an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceTab {
    Overview,
    Mods,
    Snapshots,
    Settings,
}

/// What is shown. A link carries everything the page needs to load itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    /// The first page of a section.
    Section(Section),
    Instance {
        name: String,
        tab: InstanceTab,
    },
    InstanceNew,
    InstanceImport,
    /// The choices before a launch, for the thing of this name.
    Launch(String),
    /// The game with this key: [`Spec::key`](super::games::Spec::key).
    Game(String),
}

impl Route {
    /// The entry of the navigation it belongs to.
    pub fn section(&self) -> Section {
        match self {
            Self::Section(section) => *section,
            Self::Instance { .. }
            | Self::InstanceNew
            | Self::InstanceImport
            | Self::Launch(_)
            | Self::Game(_) => Section::Library,
        }
    }
}
