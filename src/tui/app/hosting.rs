//! Your own servers: the list, the console of the selected one, who is online
//! and its settings.

use std::sync::Arc;

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rmlib::extra::instances::UpgradePlan;
use rmlib::extra::server::{
    DEFAULT_RAM, EULA_URL, PlayerAction, PlayerList, ServerContent, ServerCore, ServerState,
    is_secret_property,
};

use super::super::images::Source;
use super::super::input::Input;
use super::super::text::sanitize;
use super::list::moved;
use super::modrinth::ServerTarget;
use super::*;
use crate::shared::hosting::{Reach, loads_label};

/// How many lines of a console are kept.
const KEPT: usize = 5000;
/// Commands to go back to.
const HISTORY: usize = 100;
/// Ticks between two looks at the servers: on their screen, and elsewhere.
const OFTEN: u8 = 3;
const SELDOM: u8 = 15;

/// A server as it was last seen.
#[derive(Debug, Clone, Default)]
pub struct HostRow {
    pub name: String,
    pub dir: PathBuf,
    pub version: String,
    pub state: ServerState,
    pub players: Vec<String>,
    pub address: String,
    pub port: u16,
    /// Where others on the local network reach it.
    pub lan: Vec<Reach>,
    /// What a running server has not taken up yet; `None` if that is not known.
    pub waiting: Option<Vec<String>>,
    /// How the last run ended.
    pub exit: Option<String>,
    pub eula: bool,
    /// Anyone can join under any name.
    pub open: bool,
    pub ram: Option<String>,
    pub java: Option<String>,
    pub jvm_args: Option<String>,
    pub auto_restart: bool,
    pub backup_before_start: Option<u32>,
    pub backup_every: Option<u32>,
    pub backup_every_keep: Option<u32>,
    /// Who is on which list, with the reason or level.
    pub listed: Vec<(PlayerList, String, String)>,
    /// Those of `server.properties`, in its order; secrets are hidden already.
    pub properties: Vec<(String, String)>,
    /// It cannot be read.
    pub broken: Option<String>,
    /// The name of the chosen icon.
    pub icon: Option<String>,
    /// What is shown for it.
    pub picture: Option<Source>,
    pub core: ServerCore,
    /// The installed build of the core.
    pub build: Option<String>,
    /// The build that was chosen, not the newest stable one.
    pub chosen: Option<String>,
    /// The jar of a custom server.
    pub jar: Option<String>,
    /// What it loads; `None` for vanilla, and if that is not known.
    pub content: Option<ServerContent>,
    /// What was chosen for the jar of a custom server.
    pub loads: Option<ServerContent>,
    /// Not a server yet, but a directory with these jars that can become one.
    pub found: Option<Vec<String>>,
}

impl HostRow {
    pub fn active(&self) -> bool {
        self.state.is_active()
    }

    /// The core and its build, unless it is vanilla.
    pub fn runs(&self) -> Option<String> {
        let core = self.core.title();
        match (self.core, &self.build) {
            (ServerCore::Vanilla, _) => None,
            (ServerCore::Custom, _) => Some(match &self.jar {
                Some(jar) => format!("{core} ({jar})"),
                None => core.into(),
            }),
            (_, Some(build)) => Some(format!("{core} {build}")),
            (_, None) => Some(core.into()),
        }
    }

    /// What is typed in the game to join it from this computer.
    pub fn join_address(&self) -> String {
        let host = match self.address.as_str() {
            "0.0.0.0" | "::" => "localhost",
            address => address,
        };
        if host.contains(':') {
            format!("[{host}]:{}", self.port)
        } else {
            format!("{host}:{}", self.port)
        }
    }
}

impl Row for HostRow {
    fn id(&self) -> String {
        self.name.clone()
    }
}

/// A line of the settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PropRow {
    /// What `--unset` calls it.
    pub key: String,
    /// The option of `server edit` that sets it; `None` is `--set`.
    pub option: Option<&'static str>,
    pub label: String,
    /// What is stored; empty is the default.
    pub value: String,
    /// What the default is called.
    pub default: &'static str,
    /// A password or the like: not shown, and not given as an argument.
    pub secret: bool,
}

impl Row for PropRow {
    fn id(&self) -> String {
        self.key.clone()
    }
}

/// A player on the Players tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRow {
    /// The list; `None` is who is online.
    pub list: Option<PlayerList>,
    pub name: String,
    pub note: String,
}

impl Row for PlayerRow {
    fn id(&self) -> String {
        format!("{}/{}", self.list.map_or("", PlayerList::as_str), self.name)
    }
}

impl PlayerRow {
    /// What can be done with it.
    fn actions(&self) -> &'static [(&'static str, PlayerAction)] {
        match self.list {
            None => &[
                ("Kick", PlayerAction::Kick),
                ("Ban", PlayerAction::Ban),
                ("Make operator", PlayerAction::Op),
                ("Add to the whitelist", PlayerAction::WhitelistAdd),
            ],
            Some(PlayerList::Whitelist) => {
                &[("Remove from the whitelist", PlayerAction::WhitelistRemove)]
            }
            Some(PlayerList::Ops) => &[("Take operator rights", PlayerAction::Deop)],
            Some(PlayerList::Banned) => &[("Lift the ban", PlayerAction::Pardon)],
            Some(PlayerList::BannedIps) => &[("Lift the ban", PlayerAction::PardonIp)],
        }
    }
}

fn players_of(row: &HostRow) -> Vec<PlayerRow> {
    let online = row.players.iter().map(|name| PlayerRow {
        list: None,
        name: name.clone(),
        note: String::new(),
    });
    let listed = row.listed.iter().map(|(list, name, note)| PlayerRow {
        list: Some(*list),
        name: name.clone(),
        note: note.clone(),
    });
    online.chain(listed).collect()
}

/// A backup or a data pack on the World tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldRow {
    /// Whether the pack is enabled; `None` is a backup.
    pub pack: Option<bool>,
    /// The id of a backup, the name of a pack.
    pub name: String,
    pub note: String,
}

impl Row for WorldRow {
    fn id(&self) -> String {
        let kind = if self.pack.is_some() {
            "pack"
        } else {
            "backup"
        };
        format!("{kind}/{}", self.name)
    }
}

fn settings_of(row: &HostRow) -> Vec<PropRow> {
    let property = |key: &str| {
        let found = row.properties.iter().find(|p| p.0 == key);
        found.map(|p| p.1.clone()).unwrap_or_default()
    };
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    let on = |on: bool| if on { "true".into() } else { String::new() };
    let known = [
        ("server-ip", "address", "Address", row.address.clone(), ""),
        ("server-port", "port", "Port", property("server-port"), ""),
        ("ram", "ram", "Memory", text(&row.ram), DEFAULT_RAM),
        ("version", "version", "Version", row.version.clone(), ""),
        ("core", "core", "Core", row.core.as_str().to_string(), ""),
        (
            "core-version",
            "core-version",
            "Core build",
            text(&row.build.clone().or(row.chosen.clone())),
            if matches!(row.core, ServerCore::Vanilla | ServerCore::Custom) {
                "none"
            } else {
                "newest stable"
            },
        ),
        (
            "backup-before-start",
            "backup-before-start",
            "Backups at start",
            row.backup_before_start
                .map(|keep| keep.to_string())
                .unwrap_or_default(),
            "off",
        ),
        (
            "backup-every",
            "backup-every",
            "Backup every (hours)",
            row.backup_every
                .map(|hours| hours.to_string())
                .unwrap_or_default(),
            "off",
        ),
        (
            "backup-every-keep",
            "backup-every-keep",
            "Scheduled backups kept",
            row.backup_every_keep
                .map(|keep| keep.to_string())
                .unwrap_or_default(),
            "5",
        ),
        (
            "difficulty",
            "difficulty",
            "Difficulty",
            property("difficulty"),
            "easy",
        ),
        (
            "gamemode",
            "gamemode",
            "Game mode",
            property("gamemode"),
            "survival",
        ),
        (
            "max-players",
            "max-players",
            "Player limit",
            property("max-players"),
            "20",
        ),
        (
            "online-mode",
            "online-mode",
            "Online mode",
            property("online-mode"),
            "true",
        ),
        (
            "auto-restart",
            "auto-restart",
            "Auto restart",
            on(row.auto_restart),
            "false",
        ),
        ("java", "java", "Java", text(&row.java), "the one it needs"),
        (
            "jvm-args",
            "jvm-args",
            "Java arguments",
            text(&row.jvm_args),
            "none",
        ),
        ("icon", "icon", "Icon", text(&row.icon), "none chosen"),
    ];
    let jar =
        (row.core == ServerCore::Custom).then(|| ("jar", "jar", "Jar", text(&row.jar), "none"));
    let loads = (row.core == ServerCore::Custom).then(|| {
        let chosen = row.loads.map(|c| c.as_str().to_string());
        let chosen = chosen.unwrap_or_default();
        ("loads", "loads", "Loads", chosen, "automatic")
    });
    let mut rows: Vec<PropRow> = known
        .into_iter()
        .chain(jar)
        .chain(loads)
        .map(|(key, option, label, value, default)| PropRow {
            key: key.into(),
            option: Some(option),
            label: label.into(),
            value,
            default,
            secret: false,
        })
        .collect();
    let others: Vec<PropRow> = row
        .properties
        .iter()
        .filter(|(key, _)| rows.iter().all(|r| r.key != *key))
        .map(|(key, value)| PropRow {
            key: key.clone(),
            option: None,
            label: key.clone(),
            value: value.clone(),
            default: "",
            secret: is_secret_property(key),
        })
        .collect();
    rows.extend(others);
    rows
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HostTab {
    #[default]
    Console,
    Players,
    Settings,
    /// The mods or plugins, of a server whose core loads any.
    Content,
    World,
}

/// `mods` or `plugins`, if the interface can show what the server loads.
pub fn content_dir(content: Option<ServerContent>) -> Option<&'static str> {
    content
        .map(|content| content.dir())
        .filter(|dir| *dir == "mods" || cfg!(feature = "resman-plugins"))
}

/// A custom server has the tab also to say what its jar loads.
fn has_content(core: ServerCore, content: Option<ServerContent>) -> bool {
    content_dir(content).is_some() || (core == ServerCore::Custom && content.is_none())
}

impl HostTab {
    pub const ALL: [HostTab; 5] = [
        Self::Console,
        Self::Players,
        Self::Settings,
        Self::Content,
        Self::World,
    ];

    /// Those of a server with this core, which loads that.
    pub fn of(core: ServerCore, content: Option<ServerContent>) -> Vec<HostTab> {
        let has = has_content(core, content);
        let all = Self::ALL.into_iter();
        all.filter(|t| *t != Self::Content || has).collect()
    }

    pub fn title(self, content: Option<ServerContent>) -> &'static str {
        match self {
            Self::Content if content_dir(content) == Some("plugins") => "Plugins",
            Self::Content => "Mods",
            Self::Console => "Console",
            Self::Players => "Players",
            Self::Settings => "Settings",
            Self::World => "World",
        }
    }
}

pub use crate::shared::hosting::HostAction;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostMenu {
    Log,
    Kill,
    Backup,
    /// Do this with the player, or without one.
    Player(PlayerAction, Option<String>),
    /// Ask for the name first.
    Name(PlayerAction),
    /// Give this server the icon, or none.
    Icon(String, Option<String>),
    /// Give this server the core.
    Core(String, ServerCore),
    /// Say what its jar loads; `None` to find it out.
    Loads(String, Option<ServerContent>),
    /// This build of its core, or the newest stable one.
    Build(String, Option<String>),
}

#[derive(Debug, Clone)]
pub enum HostEffect {
    List,
    /// The output after this line; of a stopped server the end of its log, if it
    /// is not as the stamp says.
    Console(String, u64, Option<Stamp>),
    Send(String, String),
    Run(String, HostAction),
    Delete(String),
    Log(String),
    /// Play and join this address.
    Join(String),
    Player(String, PlayerAction, Option<String>),
    /// Backups and data packs.
    World(String),
    /// The names of the icons, to choose one for this server.
    Icons(String),
    /// The builds of the core for the version of this server.
    Builds(String, ServerCore, String),
    /// Whether this version is a step back for the server.
    CheckVersion(String, String),
    /// Enable or disable a data pack; `None` deletes it.
    Datapack(String, String, Option<bool>),
    /// The mods or plugins.
    Content(String),
    ToggleContent(String, PathBuf),
    RemoveContent(String, PathBuf),
    PlanUpgrade(u64, String),
    /// Server and projects, each in its newest release.
    PlanInstalls(u64, String, Vec<String>),
    /// Server, project and version.
    PlanInstall(u64, String, String, String),
    Apply(Arc<UpgradePlan>),
}

#[derive(Debug)]
pub enum ConsoleRead {
    Live(Vec<String>, u64),
    File(Option<(Vec<String>, Option<Stamp>)>),
}

#[derive(Debug)]
pub enum HostReply {
    List(Outcome<Vec<HostRow>>),
    /// Of this server, after this line.
    Console(String, u64, Outcome<ConsoleRead>),
    Sent(Outcome<()>),
    /// With what was printed, if it failed.
    Done(String, HostAction, Result<(), Vec<String>>),
    Log(String, Outcome<Vec<String>>),
    World(String, Outcome<Vec<WorldRow>>),
    Content(String, Outcome<Vec<ContentRow>>),
    Version(String, String, Outcome<bool>),
    Icons(String, Outcome<Vec<String>>),
    /// For this version, with whether each is stable.
    Builds(String, ServerCore, String, Outcome<Vec<(String, bool)>>),
}

#[derive(Debug, Default)]
pub struct Hosting {
    pub list: List<HostRow>,
    pub tab: HostTab,
    /// The keys go to the right side: the command line, or the settings.
    pub focus: bool,
    /// The output of the selected server, kept like a log.
    pub console: Logs,
    pub console_error: Option<String>,
    /// The server whose output it is.
    console_of: String,
    /// The output comes from the running server, not from its file.
    live: bool,
    cursor: u64,
    pub input: Input,
    history: Vec<String>,
    /// Which command of the history is shown.
    recall: Option<usize>,
    pub settings: List<PropRow>,
    pub players: List<PlayerRow>,
    pub world: List<WorldRow>,
    pub content: List<ContentRow>,
    /// What the list of them was read as.
    content_as: Option<ServerContent>,
    /// What is being done with which server.
    pub pending: Vec<(String, HostAction)>,
    /// A server to select once it is listed.
    pub wanted: Option<String>,
    /// One question at a time: none is asked while the last one has no answer.
    asking: bool,
    reading: bool,
    due: u8,
}

impl App {
    pub fn server(&self) -> Option<&HostRow> {
        self.hosting.list.current()
    }

    /// The servers that go on when the interface is left.
    pub fn running_servers(&self) -> Vec<String> {
        let running = self.hosting.list.all().iter().filter(|r| r.active());
        let mut names: Vec<String> = running.map(|r| r.name.clone()).collect();
        for (name, action) in &self.hosting.pending {
            let starts = matches!(action, HostAction::Start { .. } | HostAction::Restart);
            if starts && !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    pub(super) fn list_servers(&mut self) -> Vec<Effect> {
        if self.hosting.asking {
            // As soon as the answer is there
            self.hosting.due = 0;
            return Vec::new();
        }
        self.hosting.asking = true;
        self.hosting.due = if self.screen == Screen::Hosting {
            OFTEN
        } else {
            SELDOM
        };
        vec![Effect::Host(HostEffect::List)]
    }

    fn read_console(&mut self) -> Vec<Effect> {
        let watched = self.screen == Screen::Hosting && self.hosting.tab == HostTab::Console;
        if !watched || self.hosting.reading || self.hosting.console_of.is_empty() {
            return Vec::new();
        }
        self.hosting.reading = true;
        vec![Effect::Host(HostEffect::Console(
            self.hosting.console_of.clone(),
            self.hosting.cursor,
            self.hosting.console.stamp,
        ))]
    }

    /// The first look for the badge is soon, after the library.
    pub(super) fn hosting_start(&mut self) {
        self.hosting.due = 2;
    }

    pub(super) fn hosting_tick(&mut self) -> Vec<Effect> {
        self.hosting.due = self.hosting.due.saturating_sub(1);
        let mut effects = Vec::new();
        if self.hosting.due == 0 {
            effects = self.list_servers();
        }
        effects.extend(self.read_console());
        effects
    }

    pub(super) fn open_hosting(&mut self) -> Vec<Effect> {
        self.hosting.focus = false;
        self.hosting.console.editing = false;
        self.hosting.list.loading = self.hosting.list.total() == 0;
        let mut effects = self.list_servers();
        effects.extend(self.read_console());
        effects.extend(self.read_world());
        effects
    }

    /// Follows the selection: the console and the settings are its own.
    fn select_server(&mut self) -> Vec<Effect> {
        // A directory that is no server yet has nothing to read
        let server = self.server().filter(|r| r.found.is_none());
        let rows = server.map(settings_of).unwrap_or_default();
        let players = server.map(players_of).unwrap_or_default();
        let name = server.map(|r| r.name.clone()).unwrap_or_default();
        let tab_stays = server.is_some_and(|r| has_content(r.core, r.content));
        let content = server.and_then(|r| r.content);
        if self.server().is_some_and(|r| r.found.is_some()) {
            self.hosting.focus = false;
        }
        let hosting = &mut self.hosting;
        // The next server may load nothing
        if hosting.tab == HostTab::Content && !tab_stays {
            hosting.tab = HostTab::Settings;
            hosting.focus = false;
        }
        if hosting.console_of != name {
            hosting.console_of = name;
            hosting.console = Logs::default();
            hosting.console_error = None;
            hosting.live = false;
            hosting.cursor = 0;
            hosting.settings = List::default();
            hosting.settings.set(rows);
            hosting.players = List::default();
            hosting.players.set(players);
            hosting.world = List::default();
            hosting.content = List::default();
            hosting.content_as = content;
            let mut effects = self.read_console();
            effects.extend(self.read_world());
            effects.extend(self.read_content());
            return effects;
        }
        hosting.settings.set(rows);
        hosting.players.set(players);
        if hosting.content_as != content {
            hosting.content_as = content;
            hosting.content = List::default();
            return self.read_content();
        }
        Vec::new()
    }

    /// The backups and data packs, while they are looked at.
    pub(super) fn read_world(&mut self) -> Vec<Effect> {
        let watched = self.screen == Screen::Hosting && self.hosting.tab == HostTab::World;
        if !watched || self.hosting.console_of.is_empty() {
            return Vec::new();
        }
        self.hosting.world.loading = self.hosting.world.total() == 0;
        vec![Effect::Host(HostEffect::World(
            self.hosting.console_of.clone(),
        ))]
    }

    /// The mods or plugins, while they are looked at.
    pub(super) fn read_content(&mut self) -> Vec<Effect> {
        let watched = self.screen == Screen::Hosting && self.hosting.tab == HostTab::Content;
        if !watched || self.hosting.console_of.is_empty() {
            return Vec::new();
        }
        self.hosting.content.loading = self.hosting.content.total() == 0;
        vec![Effect::Host(HostEffect::Content(
            self.hosting.console_of.clone(),
        ))]
    }

    /// Searches Modrinth for what this server loads.
    fn search_for_server(&mut self) -> Vec<Effect> {
        let Some(row) = self.server() else {
            return Vec::new();
        };
        if row.core == ServerCore::Custom && row.content.is_none() {
            return self.edit_loads();
        }
        if self.loader_unknown() {
            return Vec::new();
        }
        let Some(row) = self.server() else {
            return Vec::new();
        };
        let Some(server) = ServerTarget::of(row) else {
            return Vec::new();
        };
        let kind = server.kind();
        self.search.server = Some(server);
        self.search.set_kind(kind);
        self.show(Screen::Modrinth)
    }

    /// Says so, if nothing can be looked up because the loader is not known.
    fn loader_unknown(&mut self) -> bool {
        let content = self.server().and_then(|r| r.content);
        let unknown = content.is_some_and(|c| c.loaders().is_empty());
        if unknown {
            self.info("choose the loader first: Settings, Loads");
        }
        unknown
    }

    /// The list of what the jar of the selected server can load.
    fn edit_loads(&mut self) -> Vec<Effect> {
        let Some(row) = self.server() else {
            return Vec::new();
        };
        let (name, present) = (row.name.clone(), row.loads);
        let all: Vec<_> = std::iter::once(None)
            .chain(ServerContent::ALL.into_iter().map(Some))
            .collect();
        let at = all.iter().position(|c| *c == present).unwrap_or(0);
        let item = |content: Option<ServerContent>| MenuItem {
            label: loads_label(content).into(),
            act: Act::Host(HostMenu::Loads(name.clone(), content)),
        };
        let mut list = List::of(all.into_iter().map(item).collect());
        list.select(at);
        let title = format!("What the jar of {name} loads");
        self.overlay = Overlay::Menu { title, list };
        Vec::new()
    }

    fn upgrade_server(&mut self, name: String) -> Vec<Effect> {
        if self
            .server()
            .is_some_and(|r| r.core == ServerCore::Custom && r.content.is_none())
        {
            return self.edit_loads();
        }
        if self.loader_unknown() {
            return Vec::new();
        }
        if self.offline {
            self.error("offline mode is on (--offline or Settings)");
            return Vec::new();
        }
        self.fetch("checking for upgrades", |n| {
            Effect::Host(HostEffect::PlanUpgrade(n, name))
        })
    }

    /// The keys inside the mods or plugins; `None` if the key is not one of them.
    fn server_content_key(&mut self, code: KeyCode) -> Option<Vec<Effect>> {
        let page = self.page();
        let rows = &mut self.hosting.content;
        if let Some(to) = moved(code, rows.selected, page, rows.len()) {
            rows.select(to);
            return Some(Vec::new());
        }
        let row = rows.current().cloned();
        let server = self.hosting.console_of.clone();
        let effects = match (code, row) {
            (KeyCode::Esc, _) => {
                self.hosting.focus = false;
                Vec::new()
            }
            (KeyCode::Char(' '), Some(row)) => {
                let verb = if row.enabled { "disabling" } else { "enabling" };
                let what = format!("{verb} {}", row.file);
                let toggle = Effect::Host(HostEffect::ToggleContent(server, row.path));
                self.start_job(what, toggle)
            }
            (KeyCode::Char('d'), Some(row)) => {
                let lines = vec![format!("Delete {} from '{server}' for good?", row.file)];
                let delete = Effect::Host(HostEffect::RemoveContent(server, row.path));
                self.confirm("Remove file", lines, delete);
                Vec::new()
            }
            // Not the restart and delete of the server while inside the list
            (KeyCode::Char('r' | 'd' | ' ') | KeyCode::Enter, _) => Vec::new(),
            _ => return None,
        };
        Some(effects)
    }

    /// Asks `rml server` for this, in a process that goes on without us.
    pub(super) fn run_server(&mut self, name: String, action: HostAction) -> Vec<Effect> {
        let busy = self.hosting.pending.iter().find(|p| p.0 == name);
        if let Some(&(_, doing)) = busy
            && (action != HostAction::Kill || doing == HostAction::Kill)
        {
            self.info(format!("wait: {} {name}", doing.doing()));
            return Vec::new();
        }
        self.info(format!("{} {name}…", action.doing()));
        self.hosting.pending.push((name.clone(), action));
        vec![Effect::Host(HostEffect::Run(name, action))]
    }

    fn confirm_kill(&mut self, name: String, why: &str) {
        let lines = vec![
            why.to_string(),
            format!("End '{name}' by force? What is not saved is lost."),
        ];
        let kill = Effect::Host(HostEffect::Run(name, HostAction::Kill));
        self.confirm("End server", lines, kill);
    }

    fn start_stop(&mut self) -> Vec<Effect> {
        let Some(row) = self.server() else {
            return Vec::new();
        };
        let (name, state, eula) = (row.name.clone(), row.state, row.eula);
        match state {
            ServerState::Stopped | ServerState::Crashed if !eula => {
                let lines = vec![
                    "A server needs the Minecraft EULA to be accepted:".into(),
                    EULA_URL.into(),
                    String::new(),
                    format!("Do you accept it, and start '{name}'?"),
                ];
                let start = HostAction::Start { accept_eula: true };
                let action = Effect::Host(HostEffect::Run(name, start));
                self.confirm("Minecraft EULA", lines, action);
                Vec::new()
            }
            ServerState::Stopped | ServerState::Crashed => {
                self.run_server(name, HostAction::Start { accept_eula: false })
            }
            ServerState::Orphaned => {
                self.confirm_kill(name, "Its background process is gone.");
                Vec::new()
            }
            ServerState::Stopping => {
                self.confirm_kill(name, "It has not stopped yet.");
                Vec::new()
            }
            _ => self.run_server(name, HostAction::Stop),
        }
    }

    fn join_server(&mut self) -> Vec<Effect> {
        let Some(row) = self.server() else {
            return Vec::new();
        };
        if row.state != ServerState::Running && row.state != ServerState::Starting {
            let text = format!("{} is not running; s starts it", row.name);
            self.info(text);
            return Vec::new();
        }
        let (name, version, address) = (row.name.clone(), row.version.clone(), row.join_address());
        let Some(target) = self.target() else {
            self.info("nothing to play with: 1 shows the library");
            return Vec::new();
        };
        match &target.version {
            Some(other) if *other != version => {
                let lines = vec![
                    format!("'{name}' runs Minecraft {version},"),
                    format!("but '{}' is Minecraft {other}.", target.name),
                    String::new(),
                    "Join with it anyway?".into(),
                ];
                self.confirm(
                    "Another version",
                    lines,
                    Effect::Host(HostEffect::Join(address)),
                );
                Vec::new()
            }
            _ => self.play(false, Some(("server", &address))),
        }
    }

    fn server_menu(&mut self) {
        let Some(row) = self.server() else {
            return;
        };
        let (name, active, row_core) = (row.name.clone(), row.active(), row.core);
        let content = row.content;
        let mut items = vec![
            ("Edit settings", Act::Form("server edit", Vec::new())),
            ("Back up the world", Act::Host(HostMenu::Backup)),
            ("Open the log", Act::Host(HostMenu::Log)),
            ("Send a command", Act::Form("server send", Vec::new())),
            ("Rename", Act::Form("server rename", Vec::new())),
            ("Make a copy", Act::Form("server clone", Vec::new())),
            (
                "Import a world",
                Act::Form("server world import", Vec::new()),
            ),
        ];
        if row_core != ServerCore::Custom {
            items.push(("Builds of its core", Act::Form("server builds", Vec::new())));
        }
        if self.hosting.tab == HostTab::Content {
            let server = vec![("server", name.clone())];
            match content_dir(content) {
                Some("plugins") => items.extend([
                    (
                        "Upgrade with options",
                        Act::Form("resman plugins upgrade", server.clone()),
                    ),
                    (
                        "Add plugin files",
                        Act::Form("resman plugins add", server.clone()),
                    ),
                    (
                        "All facts of a plugin",
                        Act::Form("resman plugins info", server),
                    ),
                ]),
                Some(_) => items.extend([
                    (
                        "Upgrade with options",
                        Act::Form("resman mods upgrade", server.clone()),
                    ),
                    (
                        "Add mod files",
                        Act::Form("resman mods add", server.clone()),
                    ),
                    ("All facts of a mod", Act::Form("resman mods info", server)),
                ]),
                None => {}
            }
        }
        if active {
            items.push(("End by force", Act::Host(HostMenu::Kill)));
        }
        self.open_menu(name, items);
    }

    pub(super) fn server_menu_item(&mut self, item: HostMenu) -> Vec<Effect> {
        let server = self.server().filter(|r| r.found.is_none());
        let Some(name) = server.map(|r| r.name.clone()) else {
            return Vec::new();
        };
        match item {
            HostMenu::Icon(server, icon) => {
                let stored = self.server().and_then(|r| r.icon.clone());
                // The same one again copies its file again
                if server != name || (icon.is_none() && stored.is_none()) {
                    return Vec::new();
                }
                let change = match icon {
                    Some(icon) => format!("--icon={icon}"),
                    None => "--unset=icon".into(),
                };
                self.exec(Invocation::new(["server", "edit", &change, "--", &name]))
            }
            HostMenu::Core(server, core) => {
                let other = server == name && self.server().is_some_and(|r| r.core != core);
                // It needs a jar, which the form asks for
                if other && core == ServerCore::Custom {
                    let effects = self.open_form("server edit", &[]);
                    // Over the stored one that the form is filled with
                    if let Overlay::Form(form) = &mut self.overlay {
                        form.set("core", core.as_str());
                        form.follow_core();
                        form.at = form.position("jar").unwrap_or(form.at);
                    }
                    return effects;
                }
                if other {
                    let change = format!("--core={core}");
                    let question = format!("Change '{name}' to {}?", core.title());
                    self.ask_core("Another core", &name, question, &change);
                }
                Vec::new()
            }
            HostMenu::Loads(server, content) => {
                // Automatic again is not skipped: it also ends a value that cannot be read
                let same = content.is_some() && self.server().is_some_and(|r| r.loads == content);
                if server != name || same {
                    return Vec::new();
                }
                let value = content.map_or("auto", |c| c.as_str());
                let change = format!("--loads={value}");
                self.exec(Invocation::new(["server", "edit", &change, "--", &name]))
            }
            HostMenu::Build(server, build) => {
                let Some(row) = self.server().filter(|r| r.name == server) else {
                    return Vec::new();
                };
                let core = row.core.title();
                match build {
                    Some(build) if row.chosen.as_ref() == Some(&build) => {}
                    Some(build) => {
                        let question = format!("Change '{name}' to {core} build {build}?");
                        let change = format!("--core-version={build}");
                        self.ask_core("Another build", &name, question, &change);
                    }
                    None => {
                        let question =
                            format!("Move '{name}' to the newest stable build of {core}?");
                        self.ask_core("Another build", &name, question, "--update-core");
                    }
                }
                Vec::new()
            }
            HostMenu::Log => vec![Effect::Host(HostEffect::Log(name))],
            HostMenu::Backup => self.back_up(&name),
            HostMenu::Player(action, who) => self.player_action(name, action, who),
            HostMenu::Name(action) => {
                self.overlay = Overlay::Prompt {
                    input: Input::default(),
                    kind: Prompt::Player(name, action),
                };
                Vec::new()
            }
            HostMenu::Kill => {
                self.confirm_kill(name, "It is not given time to save the world.");
                Vec::new()
            }
        }
    }

    /// A ban and operator rights are asked about first.
    pub(super) fn player_action(
        &mut self,
        server: String,
        action: PlayerAction,
        who: Option<String>,
    ) -> Vec<Effect> {
        let question = match (action, &who) {
            (PlayerAction::Ban | PlayerAction::BanIp, Some(who)) => {
                Some(("Ban", format!("Ban {who} from '{server}'?")))
            }
            (PlayerAction::Op, Some(who)) => Some((
                "Operator",
                format!("Make {who} an operator of '{server}', who can run any command?"),
            )),
            _ => None,
        };
        let effect = Effect::Host(HostEffect::Player(server, action, who));
        match question {
            Some((title, question)) => {
                self.confirm(title, vec![question], effect);
                Vec::new()
            }
            None => self.start_job("changing the players", effect),
        }
    }

    fn player_menu(&mut self) {
        let Some(row) = self.hosting.players.current().cloned() else {
            return;
        };
        let active = self.server().is_some_and(HostRow::active);
        let items: Vec<(&str, Act)> = row
            .actions()
            .iter()
            .filter(|(_, action)| active || action.removes().is_some())
            .map(|&(label, action)| {
                let who = Some(row.name.clone());
                (label, Act::Host(HostMenu::Player(action, who)))
            })
            .collect();
        if items.is_empty() {
            self.info("the server is not running");
        } else {
            self.open_menu(row.name.clone(), items);
        }
    }

    fn add_player_menu(&mut self) {
        let Some(row) = self.server() else {
            return;
        };
        if !row.active() {
            self.info("start the server to add players; Enter on one removes it");
            return;
        }
        let name = row.name.clone();
        let ask = |action| Act::Host(HostMenu::Name(action));
        let now = |action| Act::Host(HostMenu::Player(action, None));
        let items = vec![
            ("Add to the whitelist", ask(PlayerAction::WhitelistAdd)),
            ("Make an operator", ask(PlayerAction::Op)),
            ("Ban a player", ask(PlayerAction::Ban)),
            ("Ban an address", ask(PlayerAction::BanIp)),
            ("Kick a player", ask(PlayerAction::Kick)),
            ("Whitelist on", now(PlayerAction::WhitelistOn)),
            ("Whitelist off", now(PlayerAction::WhitelistOff)),
        ];
        self.open_menu(name, items);
    }

    fn back_up(&mut self, name: &str) -> Vec<Effect> {
        self.exec(Invocation::new(["server", "backup", "--", name]))
    }

    fn ask_restore(&mut self, backup: &str) {
        let Some(row) = self.server() else {
            return;
        };
        let name = row.name.clone();
        if row.active() {
            self.error(format!("{name} is running: stop it first"));
            return;
        }
        let restore = Invocation::new(["server", "restore", "--yes", "--", &name, backup]);
        let lines = vec![
            format!("Put the world of '{name}' back as in backup {backup}?"),
            "The world of now is backed up first.".into(),
        ];
        self.confirm("Restore", lines, Effect::Exec(restore));
    }

    /// The keys on the World tab; `None` if the key is not one of them.
    fn server_world_key(&mut self, code: KeyCode) -> Option<Vec<Effect>> {
        let page = self.page();
        let rows = &mut self.hosting.world;
        if let Some(to) = moved(code, rows.selected, page, rows.len()) {
            rows.select(to);
            return Some(Vec::new());
        }
        let row = rows.current().cloned();
        let server = self.hosting.console_of.clone();
        let effects = match (code, row) {
            (KeyCode::Esc, _) => {
                self.hosting.focus = false;
                Vec::new()
            }
            (KeyCode::Enter | KeyCode::Char('r'), Some(row)) if row.pack.is_none() => {
                self.ask_restore(&row.name);
                Vec::new()
            }
            (KeyCode::Enter | KeyCode::Char(' '), Some(row)) => match row.pack {
                Some(on) => self.start_job(
                    "changing the data pack",
                    Effect::Host(HostEffect::Datapack(server, row.name, Some(!on))),
                ),
                None => Vec::new(),
            },
            (KeyCode::Char('d'), Some(row)) if row.pack.is_some() => {
                let lines = vec![format!("Delete the data pack {}?", row.name)];
                let delete = Effect::Host(HostEffect::Datapack(server, row.name, None));
                self.confirm("Delete data pack", lines, delete);
                Vec::new()
            }
            // Not the restart and delete of the server while inside the list
            (KeyCode::Char('r' | 'd'), _) => Vec::new(),
            _ => return None,
        };
        Some(effects)
    }

    /// Scrolls the console; `true` if the key does that.
    fn scroll_console(&mut self, code: KeyCode) -> bool {
        let page = self.page();
        let log = &mut self.hosting.console;
        let len = log.lines.len();
        let top = if log.follow {
            len.saturating_sub(page)
        } else {
            log.top
        };
        let to = match code {
            KeyCode::PageUp => top.saturating_sub(page),
            KeyCode::PageDown => top + page,
            KeyCode::Home => 0,
            KeyCode::End => len,
            _ => return false,
        };
        // Paging down to the end follows it again
        log.follow = code == KeyCode::End || code == KeyCode::PageDown && to + page >= len;
        log.top = to.min(len.saturating_sub(1));
        log.found = None;
        true
    }

    fn search_console(&mut self, key: KeyEvent) {
        let page = self.page();
        let log = &mut self.hosting.console;
        let forward = match key.code {
            // The newest match first, then older ones
            KeyCode::Enter | KeyCode::Up => false,
            KeyCode::Down => true,
            KeyCode::Esc => {
                log.editing = false;
                log.query.clear();
                log.found = None;
                return;
            }
            _ => {
                if log.query.key(key) {
                    log.found = None;
                }
                return;
            }
        };
        if log.found.is_none() {
            log.top = log.lines.len().saturating_sub(1);
        }
        match log.find(forward, log.found.is_none(), page) {
            Ok(Some(line)) => {
                let text = format!("line {} of {}", line + 1, log.lines.len());
                self.info(text);
            }
            Ok(None) => {}
            Err(text) => self.error(text),
        }
    }

    fn command_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let hosting = &mut self.hosting;
        match key.code {
            KeyCode::Esc => hosting.focus = false,
            KeyCode::Enter => {
                let text = hosting.input.text().trim().to_string();
                if text.is_empty() {
                    return Vec::new();
                }
                hosting.input.clear();
                hosting.recall = None;
                if hosting.history.last() != Some(&text) {
                    hosting.history.push(text.clone());
                    let extra = hosting.history.len().saturating_sub(HISTORY);
                    hosting.history.drain(..extra);
                }
                hosting.console.follow = true;
                let name = hosting.console_of.clone();
                return vec![Effect::Host(HostEffect::Send(name, text))];
            }
            KeyCode::Up | KeyCode::Down => {
                let len = hosting.history.len();
                hosting.recall = match (hosting.recall, key.code) {
                    (None, KeyCode::Up) => len.checked_sub(1),
                    (Some(at), KeyCode::Up) => Some(at.saturating_sub(1)),
                    (Some(at), _) if at + 1 < len => Some(at + 1),
                    (None, _) => return Vec::new(),
                    _ => None,
                };
                let text = hosting.recall.map(|at| hosting.history[at].clone());
                hosting.input = text.unwrap_or_default().into();
            }
            KeyCode::PageUp | KeyCode::PageDown => {
                self.scroll_console(key.code);
            }
            _ => {
                hosting.input.key(key);
            }
        }
        Vec::new()
    }

    fn edit_setting(&mut self) -> Vec<Effect> {
        let (Some(server), Some(row)) = (self.server(), self.hosting.settings.current()) else {
            return Vec::new();
        };
        let (name, row) = (server.name.clone(), row.clone());
        // Chosen from a list, once it is read
        if row.option == Some("icon") {
            return vec![Effect::Host(HostEffect::Icons(name))];
        }
        if row.option == Some("loads") {
            return self.edit_loads();
        }
        if matches!(row.option, Some("core" | "core-version")) {
            return self.edit_core(row.option == Some("core"));
        }
        let value = if row.secret {
            String::new()
        } else {
            row.value.clone()
        };
        self.overlay = Overlay::Prompt {
            input: value.into(),
            kind: Prompt::Server(name, row),
        };
        Vec::new()
    }

    /// The list of cores, or the builds of the present one once they are read.
    fn edit_core(&mut self, core: bool) -> Vec<Effect> {
        let Some(row) = self.server() else {
            return Vec::new();
        };
        let (name, version) = (row.name.clone(), row.version.clone());
        let present = row.core;
        if row.active() {
            self.error(format!("{name} is running: stop it first"));
        } else if core {
            let item = |core: ServerCore| MenuItem {
                label: core.title().into(),
                act: Act::Host(HostMenu::Core(name.clone(), core)),
            };
            let mut list = List::of(ServerCore::ALL.into_iter().map(item).collect());
            list.select(
                ServerCore::ALL
                    .iter()
                    .position(|c| *c == present)
                    .unwrap_or(0),
            );
            let title = format!("Core of {name}");
            self.overlay = Overlay::Menu { title, list };
        } else if present == ServerCore::Vanilla {
            self.info("vanilla has no builds: choose a core first");
        } else if present == ServerCore::Custom {
            self.info("your own jar has no builds");
        } else {
            self.info(format!("looking up the builds of {}…", present.title()));
            return vec![Effect::Host(HostEffect::Builds(name, present, version))];
        }
        Vec::new()
    }

    /// The list to choose a build from, if it is still wanted.
    fn choose_build(
        &mut self,
        server: String,
        core: ServerCore,
        version: &str,
        builds: Vec<(String, bool)>,
    ) {
        let wanted = matches!(self.overlay, Overlay::None)
            && self.screen == Screen::Hosting
            && self.hosting.tab == HostTab::Settings;
        let found = self.server().filter(|r| wanted && r.name == server);
        let Some(row) = found.filter(|r| r.core == core && r.version == version) else {
            return;
        };
        let title = if builds.is_empty() {
            format!(
                "{} has no build for Minecraft {}",
                core.title(),
                row.version
            )
        } else {
            format!("{} build of {server}", core.title())
        };
        // After the entry for the newest one
        let at = (row.chosen.as_ref())
            .and_then(|chosen| builds.iter().position(|b| b.0 == *chosen))
            .map_or(0, |at| at + 1);
        let item = |label: String, build: Option<String>| MenuItem {
            label,
            act: Act::Host(HostMenu::Build(server.clone(), build)),
        };
        let newest = item("newest stable".into(), None);
        let items = builds.into_iter().map(|(id, stable)| {
            let mark = if stable { "  stable" } else { "" };
            item(format!("{}{mark}", sanitize(&id)), Some(id))
        });
        let mut list = List::of(std::iter::once(newest).chain(items).collect());
        list.select(at);
        self.overlay = Overlay::Menu { title, list };
    }

    fn ask_core(&mut self, title: &str, name: &str, question: String, change: &str) {
        let command = Invocation::new(["server", "edit", change, "--", name]);
        let lines = vec![question, "The world is backed up first.".into()];
        self.confirm(title, lines, Effect::Exec(command));
    }

    /// The list to choose an icon from, if it is still wanted.
    fn choose_icon(&mut self, server: String, names: Vec<String>) {
        let wanted = matches!(self.overlay, Overlay::None)
            && self.screen == Screen::Hosting
            && self.hosting.tab == HostTab::Settings;
        let Some(row) = self.server().filter(|r| wanted && r.name == server) else {
            return;
        };
        let stored = row.icon.clone();
        let title = if names.is_empty() {
            "No icons: `rml init` installs them".to_string()
        } else {
            format!("Icon of {server}")
        };
        // After the entry for none
        let at = stored
            .and_then(|stored| names.iter().position(|n| *n == stored))
            .map_or(0, |at| at + 1);
        let item = |label: String, icon: Option<String>| MenuItem {
            label,
            act: Act::Host(HostMenu::Icon(server.clone(), icon)),
        };
        let none = item("default (none chosen)".into(), None);
        let items = names.into_iter().map(|n| item(sanitize(&n), Some(n)));
        let mut list = List::of(std::iter::once(none).chain(items).collect());
        list.select(at);
        self.overlay = Overlay::Menu { title, list };
    }

    /// Writes a setting through `rml server edit`; nothing puts the default back.
    pub(super) fn save_server_setting(
        &mut self,
        name: &str,
        row: &PropRow,
        value: &str,
    ) -> Vec<Effect> {
        if row.key == "version" {
            if value.is_empty() {
                return Vec::new();
            }
            let check = HostEffect::CheckVersion(name.to_string(), value.to_string());
            self.info(format!("looking up Minecraft {value}…"));
            return vec![Effect::Host(check)];
        }
        // There is no default jar to put back
        if row.key == "jar" && value.is_empty() {
            return Vec::new();
        }
        if row.secret {
            // Empty keeps what is stored
            if value.is_empty() {
                return Vec::new();
            }
            let pipe = format!("--set-stdin={}", row.key);
            let mut command = Invocation::new(["server", "edit", &pipe, "--", name]);
            command.stdin = Some(value.to_string());
            return self.exec(command);
        }
        let change = match row.option {
            Some(_) if value.is_empty() => format!("--unset={}", row.key),
            Some(option) => format!("--{option}={value}"),
            None => format!("--set={}={value}", row.key),
        };
        let args = ["server", "edit", &change, "--", name];
        self.exec(Invocation::new(args))
    }

    pub(super) fn hosting_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let code = key.code;
        if self.hosting.console.editing {
            self.search_console(key);
            return Vec::new();
        }
        let tab = self.hosting.tab;
        if self.hosting.focus {
            match tab {
                HostTab::Console => return self.command_key(key),
                HostTab::Settings => {
                    let page = self.page();
                    let rows = &mut self.hosting.settings;
                    if let Some(to) = moved(code, rows.selected, page, rows.len()) {
                        rows.select(to);
                        return Vec::new();
                    }
                    match code {
                        KeyCode::Enter => {
                            return self.edit_setting();
                        }
                        KeyCode::Esc => {
                            self.hosting.focus = false;
                            return Vec::new();
                        }
                        _ => {}
                    }
                }
                HostTab::Players => {
                    let page = self.page();
                    let rows = &mut self.hosting.players;
                    if let Some(to) = moved(code, rows.selected, page, rows.len()) {
                        rows.select(to);
                        return Vec::new();
                    }
                    match code {
                        KeyCode::Enter => {
                            self.player_menu();
                            return Vec::new();
                        }
                        KeyCode::Esc => {
                            self.hosting.focus = false;
                            return Vec::new();
                        }
                        _ => {}
                    }
                }
                HostTab::World => {
                    if let Some(effects) = self.server_world_key(code) {
                        return effects;
                    }
                }
                HostTab::Content => {
                    if let Some(effects) = self.server_content_key(code) {
                        return effects;
                    }
                }
            }
        }
        if tab == HostTab::Console && self.scroll_console(code) {
            return Vec::new();
        }
        let list = &mut self.hosting.list;
        if let Some(to) = moved(code, list.selected, 1, list.len()) {
            list.select(to);
            return self.select_server();
        }
        if let Some(row) = self.server().filter(|r| r.found.is_some()).cloned() {
            return self.found_key(row, code);
        }
        let tabs = self.server().map_or_else(
            || HostTab::of(ServerCore::default(), None),
            |r| HostTab::of(r.core, r.content),
        );
        let count = tabs.len();
        match code {
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l' | '[' | ']') => {
                let back = matches!(code, KeyCode::Left | KeyCode::Char('h' | '['));
                let step = if back { count - 1 } else { 1 };
                let at = tabs.iter().position(|t| *t == tab).unwrap_or(0);
                self.hosting.tab = tabs[(at + step) % count];
                self.hosting.focus = false;
                let mut effects = self.read_console();
                effects.extend(self.read_world());
                effects.extend(self.read_content());
                return effects;
            }
            KeyCode::Char('n') => return self.open_form("server create", &[]),
            KeyCode::Char('R') => {
                let mut effects = self.list_servers();
                effects.extend(self.read_world());
                effects.extend(self.read_content());
                return effects;
            }
            _ => {}
        }
        let Some(row) = self.server().cloned() else {
            return self.other_key(code);
        };
        if row.broken.is_some()
            && matches!(
                code,
                KeyCode::Char('s' | 'r' | 'p' | 'm' | 'a' | 'b' | 'u' | 'w' | 'i') | KeyCode::Enter
            )
        {
            self.error(format!("{} cannot be read", row.name));
            return Vec::new();
        }
        match code {
            KeyCode::Char('s') => return self.start_stop(),
            KeyCode::Char('r') if row.active() => {
                return self.run_server(row.name, HostAction::Restart);
            }
            KeyCode::Char('r') => self.info(format!("{} is not running; s starts it", row.name)),
            KeyCode::Char('p') => return self.join_server(),
            KeyCode::Char('d') if row.active() => {
                self.error(format!("{} is running: stop it first", row.name));
            }
            KeyCode::Char('d') => self.confirm(
                "Delete server",
                vec![format!("Delete '{}' with all its worlds?", row.name)],
                Effect::Host(HostEffect::Delete(row.name)),
            ),
            KeyCode::Char('m') => self.server_menu(),
            KeyCode::Char('i') if self.offline => {
                self.error("offline mode is on (--offline or Settings)");
            }
            KeyCode::Char('i') => {
                let args = ["server", "status", "--public-ip", "--", &row.name];
                return self.exec(Invocation::new(args));
            }
            KeyCode::Char('w') if row.state == ServerState::Crashed => {
                let server = format!("--server={}", row.name);
                return self.exec(Invocation::new(["crash", &server]));
            }
            KeyCode::Char('w') => self.info(format!("{} did not crash", row.name)),
            KeyCode::Char('a') if tab == HostTab::Players => self.add_player_menu(),
            KeyCode::Char('a') if tab == HostTab::World => {
                return self.open_form("server datapack add", &[]);
            }
            KeyCode::Char('b') if tab == HostTab::World => return self.back_up(&row.name),
            KeyCode::Char('a') if tab == HostTab::Content => return self.search_for_server(),
            KeyCode::Char('u') if tab == HostTab::Content => return self.upgrade_server(row.name),
            KeyCode::Char('/') if tab == HostTab::Console => {
                self.hosting.console.editing = true;
                self.hosting.console.query.clear();
                self.hosting.console.found = None;
            }
            KeyCode::Enter => match tab {
                HostTab::Console if row.active() => self.hosting.focus = true,
                HostTab::Console => {
                    self.info(format!("{} is not running; s starts it", row.name));
                }
                HostTab::Settings => self.hosting.focus = true,
                HostTab::Players => self.hosting.focus = !self.hosting.players.is_empty(),
                HostTab::World => self.hosting.focus = !self.hosting.world.is_empty(),
                HostTab::Content if !self.hosting.content.is_empty() => self.hosting.focus = true,
                HostTab::Content if self.hosting.content.loading => {}
                HostTab::Content => return self.search_for_server(),
            },
            code => return self.other_key(code),
        }
        Vec::new()
    }

    /// The keys on a directory that is no server yet: nothing but setting it up.
    fn found_key(&mut self, row: HostRow, code: KeyCode) -> Vec<Effect> {
        match code {
            KeyCode::Enter => {
                let jars = row.found.unwrap_or_default();
                let mut values = vec![("name", row.name.as_str())];
                if !row.version.is_empty() {
                    values.push(("version_id", &row.version));
                }
                if let [jar] = &jars[..] {
                    values.push(("jar", jar));
                }
                return self.open_form("server adopt", &values);
            }
            KeyCode::Char('n') => return self.open_form("server create", &[]),
            KeyCode::Char('R') => return self.list_servers(),
            KeyCode::Left | KeyCode::Right => {}
            KeyCode::Char(
                's' | 'r' | 'p' | 'd' | 'm' | 'i' | 'w' | 'a' | 'b' | 'u' | 'h' | 'l' | '[' | ']'
                | '/' | ' ',
            ) => self.info(format!("{} is not set up: Enter sets it up", row.name)),
            code => return self.other_key(code),
        }
        Vec::new()
    }

    pub(super) fn on_host_reply(&mut self, reply: HostReply) -> Vec<Effect> {
        match reply {
            HostReply::List(result) => {
                self.hosting.asking = false;
                match result {
                    Ok(rows) => self.hosting.list.set(rows),
                    Err(e) => self.hosting.list.fail(e),
                }
                if let Some(wanted) = self.hosting.wanted.clone()
                    && self.hosting.list.select_where(|r| r.name == wanted)
                {
                    self.hosting.wanted = None;
                }
                let effects = self.select_server();
                if self.server().is_some_and(|r| !r.active())
                    && self.hosting.tab == HostTab::Console
                {
                    self.hosting.focus = false;
                }
                return effects;
            }
            HostReply::Console(name, after, result) => {
                self.hosting.reading = false;
                // Another server is selected now, or was selected again
                if name != self.hosting.console_of || after != self.hosting.cursor {
                    return self.read_console();
                }
                self.take_console(result);
            }
            HostReply::World(name, result) => {
                if name == self.hosting.console_of {
                    self.hosting.world.loading = false;
                    match result {
                        Ok(rows) => self.hosting.world.set(rows),
                        Err(e) => self.hosting.world.fail(e),
                    }
                }
            }
            HostReply::Content(name, result) => {
                if name == self.hosting.console_of {
                    self.hosting.content.loading = false;
                    match result {
                        Ok(rows) => self.hosting.content.set(rows),
                        Err(e) => self.hosting.content.fail(e),
                    }
                    if self.hosting.content.is_empty() && self.hosting.tab == HostTab::Content {
                        self.hosting.focus = false;
                    }
                }
            }
            HostReply::Version(name, version, result) => match result {
                Ok(older) if matches!(self.overlay, Overlay::None) => {
                    self.ask_version(&name, &version, older);
                }
                Ok(_) => {}
                Err(e) => self.error(e),
            },
            HostReply::Sent(Ok(())) => return self.read_console(),
            HostReply::Sent(Err(e)) => self.error(e),
            HostReply::Done(name, action, result) => {
                let pending = &mut self.hosting.pending;
                if let Some(at) = pending.iter().position(|p| *p == (name.clone(), action)) {
                    pending.remove(at);
                }
                match result {
                    Ok(()) => {
                        let done = match action {
                            HostAction::Start { .. } => "started",
                            HostAction::Stop | HostAction::Kill => "stopped",
                            HostAction::Restart => "restarted",
                        };
                        self.info(format!("{name} {done}"));
                    }
                    Err(lines) => self.server_failed(name, action, lines),
                }
                return self.list_servers();
            }
            HostReply::Icons(server, result) => match result {
                Ok(names) => self.choose_icon(server, names),
                Err(e) => self.error(e),
            },
            HostReply::Builds(server, core, version, result) => match result {
                Ok(builds) => self.choose_build(server, core, &version, builds),
                Err(e) => self.error(e),
            },
            HostReply::Log(name, result) => match result {
                Ok(lines) if matches!(self.overlay, Overlay::None) => {
                    let mut page = Page::new(format!("Log of {name}"), lines);
                    page.scroll = page.lines.len().saturating_sub(self.page());
                    self.overlay = Overlay::Help(page);
                }
                Ok(_) => {}
                Err(e) => self.error(e),
            },
        }
        Vec::new()
    }

    fn ask_version(&mut self, name: &str, version: &str, older: bool) {
        let change = format!("--version={version}");
        let mut args = vec!["server", "edit", change.as_str()];
        let mut lines = vec![format!("Change '{name}' to Minecraft {version}?")];
        if older {
            args.push("--allow-downgrade");
            lines.push("It is not newer: an older version may damage the world.".into());
        }
        lines.push("The world is backed up first.".into());
        args.extend(["--", name]);
        let title = if older {
            "Downgrade"
        } else {
            "Another version"
        };
        self.confirm(title, lines, Effect::Exec(Invocation::new(args)));
    }

    fn server_failed(&mut self, name: String, action: HostAction, lines: Vec<String>) {
        let last = lines.iter().rfind(|l| !l.trim().is_empty());
        let text = format!(
            "{name}: {}",
            last.map_or("`rml server` failed", |l| l.trim())
        );
        self.error(text);
        if !matches!(self.overlay, Overlay::None) {
            return;
        }
        if action == HostAction::Stop {
            self.confirm_kill(name, "It did not stop; it may still be saving the world.");
        } else {
            let title = format!("{} {name} failed", action.doing());
            self.overlay = Overlay::Help(Page::new(title, lines));
        }
    }

    fn take_console(&mut self, result: Outcome<ConsoleRead>) {
        let hosting = &mut self.hosting;
        let log = &mut hosting.console;
        hosting.console_error = None;
        match result {
            Ok(ConsoleRead::Live(lines, next)) => {
                // From the file until now, or the server was started again
                if !hosting.live || next < hosting.cursor {
                    log.lines.clear();
                    log.stamp = None;
                    log.found = None;
                    log.follow = true;
                }
                hosting.live = true;
                hosting.cursor = next;
                log.lines.extend(lines);
                let extra = log.lines.len().saturating_sub(KEPT);
                log.lines.drain(..extra);
                log.top = log.top.saturating_sub(extra);
                log.found = log.found.and_then(|at| at.checked_sub(extra));
            }
            Ok(ConsoleRead::File(tail)) => {
                if std::mem::take(&mut hosting.live) {
                    log.follow = true;
                }
                hosting.cursor = 0;
                if let Some((lines, stamp)) = tail {
                    log.lines = lines;
                    log.stamp = stamp;
                    log.found = log.found.filter(|&at| at < log.lines.len());
                }
            }
            Err(e) => hosting.console_error = Some(e),
        }
    }
}
