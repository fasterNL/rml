//! What the screens show, what they ask for and what they get.

use std::path::PathBuf;
use std::sync::Arc;

use rmlib::extra::instances::{UpgradeKind, UpgradePlan};

use super::super::background::BackgroundEffect;
use super::super::form::{Form, Invocation, Spec};
use super::super::images::Source;
use super::super::input::Input;
use super::super::suggest::{Ask, Candidate};
use super::super::text::Output;
use super::curseforge::{PlanRequest, Site};
#[cfg(feature = "server")]
use super::hosting::{HostEffect, HostMenu, HostReply, PropRow};
use super::list::{List, Row, moved};
pub use crate::shared::Outcome;
pub use crate::shared::accounts::{AccountRow, SiteRow, SkinRow, SkinSource};
pub use crate::shared::library::{LibraryRow, Target, TargetKind};
pub use crate::shared::logs::{LogSource, Stamp};
use ratatui::crossterm::event::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Library,
    Content,
    Modrinth,
    Versions,
    Accounts,
    Logs,
    Settings,
    Commands,
    #[cfg(feature = "server")]
    Hosting,
}

impl Screen {
    /// In the order of their number keys.
    pub const ALL: &[Screen] = &[
        Self::Library,
        Self::Content,
        Self::Modrinth,
        Self::Versions,
        Self::Accounts,
        Self::Logs,
        Self::Settings,
        Self::Commands,
        #[cfg(feature = "server")]
        Self::Hosting,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Library => "Library",
            Self::Content => "Content",
            Self::Modrinth => "Modrinth",
            Self::Versions => "Versions",
            Self::Accounts => "Accounts",
            Self::Logs => "Logs",
            Self::Settings => "Settings",
            Self::Commands => "Commands",
            #[cfg(feature = "server")]
            Self::Hosting => "Hosting",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }
}

impl Row for LibraryRow {
    fn id(&self) -> String {
        format!("{:?} {}", self.target.kind, self.target.name)
    }

    fn text(&self) -> String {
        let t = &self.target;
        format!(
            "{} {} {} {}",
            t.name,
            t.version.as_deref().unwrap_or(""),
            t.loader.unwrap_or(""),
            self.pack
        )
    }
}

pub use crate::shared::content::{ContentKind, ContentRow, ServerRow};

impl Row for ContentRow {
    fn id(&self) -> String {
        self.file.clone()
    }

    fn text(&self) -> String {
        format!("{} {} {}", self.file, self.name, self.about)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Hit {
    pub site: Site,
    pub id: String,
    pub kind: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub categories: Vec<String>,
    pub downloads: u64,
    pub follows: u64,
    pub updated: String,
    pub icon: Option<Source>,
}

impl Row for Hit {
    fn id(&self) -> String {
        self.id.clone()
    }
}

/// Filters of a search; an empty text filters nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchRequest {
    pub site: Site,
    pub query: String,
    pub kind: String,
    pub game_version: String,
    pub loader: String,
    pub category: String,
    pub client_side: String,
    pub server_side: String,
    pub index: String,
    pub page: u32,
    pub limit: u32,
}

#[derive(Debug, Clone)]
pub struct SnapshotRow {
    pub id: u64,
    pub label: String,
}

impl Row for SnapshotRow {
    fn id(&self) -> String {
        self.id.to_string()
    }
}

#[derive(Debug, Clone)]
pub struct BackupRow {
    pub id: String,
    pub label: String,
}

impl Row for BackupRow {
    fn id(&self) -> String {
        self.id.clone()
    }
}

pub use crate::shared::versions::VersionRow;

impl Row for VersionRow {
    fn id(&self) -> String {
        self.id.clone()
    }
}

pub use crate::shared::versions::LoaderRow;

impl Row for LoaderRow {
    fn id(&self) -> String {
        self.version.clone()
    }
}

#[derive(Debug, Clone, Default)]
pub struct JavaRow {
    pub name: String,
    pub version: String,
    pub managed: bool,
    pub path: String,
}

impl Row for JavaRow {
    fn id(&self) -> String {
        self.name.clone()
    }

    fn text(&self) -> String {
        format!("{} {}", self.name, self.version)
    }
}

impl Row for AccountRow {
    fn id(&self) -> String {
        format!("{} {}", self.provider, self.name)
    }
}

impl Row for SiteRow {
    fn id(&self) -> String {
        self.nickname.clone()
    }
}

impl Row for SkinRow {
    fn id(&self) -> String {
        self.id.to_string()
    }

    fn text(&self) -> String {
        format!("{} {}", self.id, self.tags.join(" "))
    }
}

#[derive(Debug, Clone, Default)]
pub struct SettingRow {
    /// A directory key or an appearance setting.
    pub key: &'static str,
    pub about: &'static str,
    pub configured: String,
    pub effective: String,
    pub default: String,
    /// The value comes from a flag or a variable of this run.
    pub overridden: bool,
    pub exists: bool,
    pub writable: bool,
}

impl Row for SettingRow {
    fn id(&self) -> String {
        self.key.into()
    }
}

impl Row for BackgroundEffect {
    fn id(&self) -> String {
        self.name().into()
    }
}

impl Row for Spec {
    fn id(&self) -> String {
        self.title()
    }

    fn text(&self) -> String {
        format!("{} {}", self.title(), self.about)
    }
}

/// A text shown over the screen.
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub title: String,
    pub lines: Vec<String>,
    pub scroll: usize,
}

impl Page {
    pub fn new(title: impl Into<String>, lines: Vec<String>) -> Self {
        Self {
            title: title.into(),
            lines,
            scroll: 0,
        }
    }

    pub fn key(&mut self, code: KeyCode, page: usize) -> bool {
        let to = moved(code, self.scroll, page, self.lines.len());
        if let Some(to) = to {
            self.scroll = to;
        }
        to.is_some()
    }
}

#[derive(Debug, Clone, Default)]
pub struct DependencyRequest {
    pub project: Hit,
    pub version: Option<String>,
    pub game: String,
    pub loader: String,
    /// The game directory, to see what is there already.
    pub dir: PathBuf,
}

/// Something a version of a project names as its dependency.
#[derive(Debug, Clone, Default)]
pub struct DependencyRow {
    /// Without an id it is not on the site.
    pub hit: Hit,
    /// `required`, `optional`, `incompatible` or `embedded`.
    pub kind: String,
    pub installed: bool,
}

impl Row for DependencyRow {
    fn id(&self) -> String {
        format!("{} {}", self.hit.id, self.hit.title)
    }

    fn text(&self) -> String {
        format!("{} {}", self.hit.title, self.kind)
    }
}

/// A version of a project, for CurseForge a file.
#[derive(Debug, Clone, Default)]
pub struct ReleaseRow {
    pub id: String,
    pub number: String,
    /// `release`, `beta` or `alpha`.
    pub channel: String,
    pub date: String,
    pub games: String,
    pub loaders: String,
}

impl Row for ReleaseRow {
    fn id(&self) -> String {
        self.id.clone()
    }

    fn text(&self) -> String {
        let Self {
            number, channel, ..
        } = self;
        format!("{number} {channel} {} {}", self.games, self.loaders)
    }
}

#[derive(Debug, Clone, Default)]
pub struct PlanView {
    pub page: Page,
    pub empty: bool,
    pub blocked: bool,
    /// It was made for a server of one's own, not for an instance.
    pub server: bool,
    /// Asks for it again, if some files are for a browser.
    pub again: Option<PlanRequest>,
    /// Absent only in tests.
    pub plan: Option<Arc<UpgradePlan>>,
}

#[derive(Debug, Clone, Default)]
pub struct ProjectView {
    pub hit: Hit,
    pub facts: Vec<(&'static str, String)>,
    pub page: Page,
    /// Pictures and their captions.
    pub gallery: Vec<(Source, String)>,
    /// The picture shown instead of the text.
    pub picture: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prompt {
    Clone(String),
    Snapshot(String),
    Directory,
    Setting(&'static str),
    /// A setting of the server with this name.
    #[cfg(feature = "server")]
    Server(String, PropRow),
    /// The name or address this is to be done with, on the server.
    #[cfg(feature = "server")]
    Player(String, rmlib::extra::server::PlayerAction),
}

/// What a line of a menu does.
#[derive(Debug, Clone)]
pub enum Act {
    /// Opens the form of a command, with these arguments filled in.
    Form(&'static str, Vec<(&'static str, String)>),
    Exec(Invocation),
    Theme(usize),
    #[cfg(feature = "server")]
    Host(HostMenu),
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    pub label: String,
    pub act: Act,
}

impl Row for MenuItem {
    fn id(&self) -> String {
        self.label.clone()
    }
}

#[derive(Debug, Default)]
pub enum Overlay {
    #[default]
    None,
    Help(Page),
    Confirm {
        lines: Page,
        action: Box<Effect>,
        /// What a no leads back to.
        back: Box<Overlay>,
    },
    Prompt {
        kind: Prompt,
        input: Input,
    },
    Snapshots {
        instance: String,
        list: List<SnapshotRow>,
    },
    Backups {
        dir: PathBuf,
        world: String,
        list: List<BackupRow>,
    },
    Project(Box<ProjectView>),
    /// Which version to install.
    Releases {
        hit: Box<Hit>,
        list: List<ReleaseRow>,
    },
    Dependencies {
        title: String,
        list: List<DependencyRow>,
        /// Ids of the projects to install together.
        marked: Vec<String>,
    },
    Plan(PlanView),
    Menu {
        title: String,
        list: List<MenuItem>,
    },
    ThemePicker {
        list: List<MenuItem>,
        original: usize,
    },
    BackgroundPicker(List<BackgroundEffect>),
    Form(Box<Form>),
    #[cfg(feature = "discord")]
    Discord(Box<super::DiscordView>),
    /// The filters of the search, as the arguments of its command.
    Filters(Box<Form>),
    /// The output of the last command.
    Console,
    /// The terminal of a game or a login.
    Terminal,
}

#[derive(Debug, Clone)]
pub enum Effect {
    Quit,
    Redraw,
    /// Forget keys typed before a question was on screen.
    FlushInput,
    LoadLibrary(u64),
    AddDirectory(PathBuf),
    ForgetDirectory(PathBuf),
    /// Make the missing instances directory.
    MakeDirectory(PathBuf),
    LoadContent(u64, Target, ContentKind),
    Toggle(ContentKind, PathBuf),
    Remove(PathBuf),
    BackupWorld(PathBuf, String),
    LoadBackups(u64, PathBuf, String),
    /// Show a picture in the system's viewer.
    OpenPicture(PathBuf),
    /// The game directory and the file name.
    DeleteScreenshot(PathBuf, String),
    /// The game directory and the server that was listed there.
    RemoveServer(PathBuf, ServerRow),
    RestoreWorld {
        dir: PathBuf,
        world: String,
        backup: String,
    },
    Clone(String, String),
    Delete(String),
    Snapshot(String, String),
    LoadSnapshots(u64, String),
    Recover(String),
    PlanRollback(u64, String, u64),
    Rollback(String, u64),
    PlanUpgrade(u64, String, UpgradeKind),
    /// Versions of a project for this Minecraft version and loader, if known.
    Releases(u64, Box<Hit>, String, String),
    /// What a project needs: of this version, or of the newest that fits.
    Dependencies(u64, Box<DependencyRequest>),
    /// Instance and projects, each in its newest release.
    PlanInstalls(u64, String, Vec<String>),
    /// Instance, project and version.
    PlanInstall(u64, String, String, String),
    PlanCurseforge(u64, Box<PlanRequest>),
    Apply(Option<Arc<UpgradePlan>>),
    /// This version of a modpack as a new instance.
    InstallPack(String),
    Search(u64, SearchRequest),
    Project(u64, String),
    CurseforgeProject(u64, String),
    /// Drop the plan or details still being fetched.
    CancelFetch,
    CancelSearch,
    /// The flag leaves the network out.
    LoadVersions(u64, bool),
    LoadLoaders(u64, &'static str, String, bool),
    LoadJava(u64),
    RemoveVersion(String),
    /// The Java a Minecraft version needs.
    LoadJavaNeeded(String),
    LoadAccounts(u64),
    /// With `true` the site is not asked.
    LoadSite(u64, bool),
    /// With the page, and the words of the command that searches, if any.
    LoadSkins(u64, SkinSource, u32, Vec<std::ffi::OsString>),
    LoadSettings(u64),
    /// Count what the data directories take.
    LoadSizes(u64),
    CancelSizes,
    SetPath(&'static str, Option<String>),
    SaveTheme(String),
    /// The `offline` or `images` row, on or off.
    SaveSwitch(&'static str, bool),
    SaveBackground(BackgroundEffect),
    #[cfg(feature = "discord")]
    LoadDiscord(u64),
    #[cfg(feature = "discord")]
    SaveDiscord(Box<crate::shared::discord::Draft>),
    LoadLog(u64, PathBuf, LogSource, Option<Stamp>),
    Crash(u64, Target),
    /// Run `rml` in the background and show its output.
    Exec(Invocation),
    StopExec,
    /// Run `rml` on the normal screen; the name is for messages.
    Terminal(Invocation, String),
    Suggest(u64, Box<Ask>),
    /// Keys for the program in the terminal, and its rows and columns.
    #[cfg_attr(not(unix), allow(dead_code))]
    Type(Vec<u8>),
    #[cfg_attr(not(unix), allow(dead_code))]
    Resize((u16, u16)),
    #[cfg(feature = "server")]
    Host(HostEffect),
}

#[derive(Debug)]
pub enum Reply {
    Library(u64, Outcome<Vec<LibraryRow>>),
    Content(u64, Outcome<Vec<ContentRow>>),
    Backups(u64, Outcome<(PathBuf, String, Vec<BackupRow>)>),
    /// Whether the system's viewer took the picture.
    #[cfg_attr(not(feature = "resman-screenshots"), allow(dead_code))]
    Opened(Outcome<()>),
    /// Hits and how many there are in all.
    Search(u64, Outcome<(Vec<Hit>, u64)>),
    Project(u64, Outcome<Box<ProjectView>>),
    Releases(u64, Outcome<(Box<Hit>, Vec<ReleaseRow>)>),
    /// The project with the version, and what it needs.
    Dependencies(u64, Outcome<(String, Vec<DependencyRow>)>),
    Plan(u64, Outcome<PlanView>),
    /// A plan that was being applied, with the problems found meanwhile.
    Blocked(PlanView),
    /// Snapshots, newest first, and whether a change was interrupted.
    Snapshots(u64, Outcome<(Vec<SnapshotRow>, bool)>),
    RollbackPlan(u64, Outcome<(String, u64, Vec<String>)>),
    /// The versions, and why only the installed ones are there.
    Versions(u64, Outcome<(Vec<VersionRow>, Option<String>)>),
    Loaders(u64, Outcome<Vec<LoaderRow>>),
    Java(u64, Outcome<Vec<JavaRow>>),
    /// The version and its Java major.
    JavaNeeded(String, Outcome<u32>),
    Accounts(u64, Outcome<Vec<AccountRow>>),
    /// Nothing without a login.
    Site(u64, Outcome<Option<SiteRow>>),
    /// The skins and how many pages there are.
    Skins(u64, Outcome<(Vec<SkinRow>, u32)>),
    Settings(u64, Outcome<Vec<SettingRow>>),
    #[cfg(feature = "discord")]
    Discord(u64, Outcome<Box<crate::shared::discord::Draft>>),
    /// What one directory takes, by the key of its setting.
    Size(u64, Outcome<(&'static str, rmlib::core::dir_size::DirSize)>),
    Log(u64, Outcome<Option<(Vec<String>, Option<Stamp>)>>),
    Crash(u64, Vec<String>),
    Output(Vec<Output>),
    Exited(Outcome<String>),
    /// What the program in the terminal wrote, and how it ended.
    #[cfg_attr(not(unix), allow(dead_code))]
    Printed(Vec<u8>),
    /// What fits the field of a form.
    Suggested(u64, Vec<Candidate>),
    #[cfg_attr(not(unix), allow(dead_code))]
    Returned(Outcome<String>),
    Progress(String),
    JobDone(Outcome<String>),
    #[cfg(feature = "server")]
    Host(HostReply),
}
