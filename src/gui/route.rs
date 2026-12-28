//! Where in the interface one can be.

use clap::ValueEnum;
use rmlib::extra::modrinth::ProjectType;

use super::icons::Icon;
use super::prefs::choice;
use super::strings;
use crate::shared::curseforge::Site;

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
    /// In the navigation: that of both sites is named after the one it opens.
    pub fn name(self, site: Site) -> &'static str {
        match self {
            Self::Modrinth => site.title(),
            _ => self.title(),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Home => strings::nav_home(),
            Self::Library => strings::nav_library(),
            Self::Modrinth => strings::nav_modrinth(),
            Self::Versions => strings::nav_versions(),
            Self::Servers => strings::nav_servers(),
            Self::Accounts => strings::nav_accounts(),
            Self::Skins => strings::nav_skins(),
            Self::Logs => strings::nav_logs(),
            Self::Commands => strings::nav_commands(),
            Self::Clean => strings::nav_clean(),
            Self::Appearance => strings::nav_appearance(),
            Self::Settings => strings::nav_settings(),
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
    // Added with the page of an instance
    ResourcePacks,
    Shaders,
    Worlds,
    Servers,
    Screenshots,
    Logs,
}

/// The tabs of a server of one's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerTab {
    Console,
    Players,
    Settings,
    World,
    /// Mods or plugins, as the core takes.
    Content,
}

/// Where something of Modrinth is installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    Instance(String),
    Server(String),
    Folder(std::path::PathBuf),
}

impl Destination {
    /// Servers take nothing from CurseForge.
    pub fn takes(&self, site: Site) -> bool {
        site == Site::Modrinth || !matches!(self, Self::Server(_))
    }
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
    /// The same with this version of Minecraft chosen.
    InstanceOf(String),
    InstanceImport,
    /// The same with this folder or file read at once.
    ImportFile(String),
    /// The choices before a launch, for the thing of this name.
    Launch(String),
    /// The game with this key: [`Spec::key`](super::games::Spec::key).
    Game(String),
    /// The search of a site for one type of content, with what takes it chosen
    /// and the filters that fit.
    Find {
        site: Site,
        into: Option<Destination>,
        kind: ProjectType,
    },
    /// A project of Modrinth or CurseForge.
    Project {
        site: Site,
        id: String,
        into: Option<Destination>,
        /// Show the plan of an install at once.
        install: bool,
        /// The version to install instead of the newest that fits.
        version: Option<String>,
    },
    /// Accounts, with the sign-in with Microsoft open.
    AddAccount,
    /// Skins, with this account of the skin site chosen.
    SkinsOf(String),
    /// The first run.
    Welcome,
    /// A server of one's own.
    Server {
        name: String,
        tab: ServerTab,
    },
    ServerNew,
    /// The same for the jar of this path.
    ServerFrom(String),
    /// What Discord shows.
    #[cfg(feature = "discord")]
    Discord,
}

impl Route {
    /// The entry of the navigation it belongs to.
    pub fn section(&self) -> Section {
        match self {
            Self::Section(section) => *section,
            Self::Instance { .. }
            | Self::InstanceNew
            | Self::InstanceOf(_)
            | Self::InstanceImport
            | Self::ImportFile(_)
            | Self::Launch(_)
            | Self::Game(_) => Section::Library,
            Self::Project { .. } | Self::Find { .. } => Section::Modrinth,
            Self::AddAccount => Section::Accounts,
            Self::SkinsOf(_) => Section::Skins,
            Self::Welcome => Section::Home,
            Self::Server { .. } | Self::ServerNew | Self::ServerFrom(_) => Section::Servers,
            #[cfg(feature = "discord")]
            Self::Discord => Section::Settings,
        }
    }
}
