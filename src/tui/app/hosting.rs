//! Your own servers: the list, the console of the selected one, who is online
//! and its settings.

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rmlib::extra::server::{DEFAULT_RAM, EULA_URL, ServerState};

use super::super::input::Input;
use super::list::moved;
use super::*;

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
    pub version: String,
    pub state: ServerState,
    pub players: Vec<String>,
    pub address: String,
    pub port: u16,
    /// How the last run ended.
    pub exit: Option<String>,
    pub eula: bool,
    /// Anyone can join under any name.
    pub open: bool,
    pub ram: Option<String>,
    pub java: Option<String>,
    pub jvm_args: Option<String>,
    pub auto_restart: bool,
    /// Those of `server.properties`, in its order.
    pub properties: Vec<(String, String)>,
    /// It cannot be read.
    pub broken: Option<String>,
}

impl HostRow {
    pub fn active(&self) -> bool {
        self.state.is_active()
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
}

impl Row for PropRow {
    fn id(&self) -> String {
        self.key.clone()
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
    ];
    let mut rows: Vec<PropRow> = known
        .into_iter()
        .map(|(key, option, label, value, default)| PropRow {
            key: key.into(),
            option: Some(option),
            label: label.into(),
            value,
            default,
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
}

impl HostTab {
    pub const ALL: [HostTab; 3] = [Self::Console, Self::Players, Self::Settings];

    pub fn title(self) -> &'static str {
        match self {
            Self::Console => "Console",
            Self::Players => "Players",
            Self::Settings => "Settings",
        }
    }

    fn at(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
}

/// Something `rml server` is asked to do with a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostAction {
    Start { accept_eula: bool },
    Stop,
    Restart,
    Kill,
}

impl HostAction {
    pub fn doing(self) -> &'static str {
        match self {
            Self::Start { .. } => "starting",
            Self::Stop => "stopping",
            Self::Restart => "restarting",
            Self::Kill => "ending",
        }
    }

    pub fn args(self, name: &str) -> Vec<String> {
        let words: &[&str] = match self {
            Self::Start { accept_eula: false } => &["start"],
            Self::Start { accept_eula: true } => &["start", "--accept-eula"],
            Self::Stop => &["stop"],
            Self::Restart => &["restart"],
            Self::Kill => &["stop", "--force"],
        };
        let words = ["server"].iter().chain(words).copied();
        let words = words.chain(["--", name]);
        words.map(str::to_string).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostMenu {
    Log,
    Kill,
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
        effects
    }

    /// Follows the selection: the console and the settings are its own.
    fn select_server(&mut self) -> Vec<Effect> {
        let rows = self.server().map(settings_of).unwrap_or_default();
        let name = self.server().map(|r| r.name.clone()).unwrap_or_default();
        let hosting = &mut self.hosting;
        if hosting.console_of != name {
            hosting.console_of = name;
            hosting.console = Logs::default();
            hosting.console_error = None;
            hosting.live = false;
            hosting.cursor = 0;
            hosting.settings = List::default();
            hosting.settings.set(rows);
            return self.read_console();
        }
        hosting.settings.set(rows);
        Vec::new()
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
        let (name, active) = (row.name.clone(), row.active());
        let mut items = vec![
            ("Edit settings", Act::Form("server edit", Vec::new())),
            ("Open the log", Act::Host(HostMenu::Log)),
            ("Send a command", Act::Form("server send", Vec::new())),
        ];
        if active {
            items.push(("End by force", Act::Host(HostMenu::Kill)));
        }
        self.open_menu(name, items);
    }

    pub(super) fn server_menu_item(&mut self, item: HostMenu) -> Vec<Effect> {
        let Some(name) = self.server().map(|r| r.name.clone()) else {
            return Vec::new();
        };
        match item {
            HostMenu::Log => vec![Effect::Host(HostEffect::Log(name))],
            HostMenu::Kill => {
                self.confirm_kill(name, "It is not given time to save the world.");
                Vec::new()
            }
        }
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

    fn edit_setting(&mut self) {
        let (Some(server), Some(row)) = (self.server(), self.hosting.settings.current()) else {
            return;
        };
        let (name, row) = (server.name.clone(), row.clone());
        self.overlay = Overlay::Prompt {
            input: row.value.clone().into(),
            kind: Prompt::Server(name, row),
        };
    }

    /// Writes a setting through `rml server edit`; nothing puts the default back.
    pub(super) fn save_server_setting(
        &mut self,
        name: &str,
        row: &PropRow,
        value: &str,
    ) -> Vec<Effect> {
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
                            self.edit_setting();
                            return Vec::new();
                        }
                        KeyCode::Esc => {
                            self.hosting.focus = false;
                            return Vec::new();
                        }
                        _ => {}
                    }
                }
                HostTab::Players => self.hosting.focus = false,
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
        let count = HostTab::ALL.len();
        match code {
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l' | '[' | ']') => {
                let back = matches!(code, KeyCode::Left | KeyCode::Char('h' | '['));
                let step = if back { count - 1 } else { 1 };
                self.hosting.tab = HostTab::ALL[(tab.at() + step) % count];
                self.hosting.focus = false;
                return self.read_console();
            }
            KeyCode::Char('n') => return self.open_form("server create", &[]),
            KeyCode::Char('R') => return self.list_servers(),
            _ => {}
        }
        let Some(row) = self.server().cloned() else {
            return self.other_key(code);
        };
        if row.broken.is_some()
            && matches!(code, KeyCode::Char('s' | 'r' | 'p' | 'm') | KeyCode::Enter)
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
                HostTab::Players => {}
            },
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
