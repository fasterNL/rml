//! The state of the interface and how keys and results change it. Nothing here
//! does input or output: the work to do is returned as [`Effect`]s.

use std::path::PathBuf;
use std::sync::Arc;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rmlib::extra::instances::UpgradePlan;

/// Which loaders this build can create.
pub const LOADERS: &[&str] = &[
    "none",
    #[cfg(feature = "fabric")]
    "fabric",
    #[cfg(feature = "neoforge")]
    "neoforge",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Instances,
    Mods,
    Search,
    Logs,
}

impl Screen {
    pub const ALL: [Screen; 4] = [Self::Instances, Self::Mods, Self::Search, Self::Logs];

    pub fn title(self) -> &'static str {
        match self {
            Self::Instances => "Instances",
            Self::Mods => "Mods",
            Self::Search => "Search",
            Self::Logs => "Logs",
        }
    }
}

#[derive(Debug)]
pub struct List<T> {
    pub items: Vec<T>,
    pub selected: usize,
    pub loading: bool,
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected: 0,
            loading: false,
        }
    }
}

impl<T> List<T> {
    pub fn current(&self) -> Option<&T> {
        self.items.get(self.selected)
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index.min(self.items.len().saturating_sub(1));
    }

    /// Handles the movement keys.
    fn key(&mut self, code: KeyCode, page: usize) -> bool {
        let to = moved(code, self.selected, page, self.items.len());
        if let Some(to) = to {
            self.select(to);
        }
        to.is_some()
    }
}

/// Where a movement key leads from `at` in a list of `len` rows.
fn moved(code: KeyCode, at: usize, page: usize, len: usize) -> Option<usize> {
    let to = match code {
        KeyCode::Up | KeyCode::Char('k') => at.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => at.saturating_add(1),
        KeyCode::PageUp => at.saturating_sub(page),
        KeyCode::PageDown => at.saturating_add(page),
        KeyCode::Home | KeyCode::Char('g') => 0,
        KeyCode::End | KeyCode::Char('G') => usize::MAX,
        _ => return None,
    };
    Some(to.min(len.saturating_sub(1)))
}

#[derive(Debug, Clone, Default)]
pub struct InstanceRow {
    pub name: String,
    pub version: String,
    /// `fabric` or `neoforge`.
    pub loader: Option<&'static str>,
    pub pack: String,
    pub details: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ModRow {
    pub path: PathBuf,
    pub file: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Hit {
    pub id: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub downloads: u64,
}

#[derive(Debug, Clone)]
pub struct SnapshotRow {
    pub id: u64,
    pub label: String,
}

/// A text shown over the screen.
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub title: String,
    pub lines: Vec<String>,
    pub scroll: usize,
}

impl Page {
    fn key(&mut self, code: KeyCode, page: usize) -> bool {
        let to = moved(code, self.scroll, page, self.lines.len());
        if let Some(to) = to {
            self.scroll = to;
        }
        to.is_some()
    }
}

#[derive(Debug, Clone, Default)]
pub struct PlanView {
    pub page: Page,
    pub empty: bool,
    pub blocked: bool,
    /// Absent only in tests.
    pub plan: Option<Arc<UpgradePlan>>,
}

#[derive(Debug, Clone, Default)]
pub struct CreateForm {
    pub field: usize,
    pub name: String,
    pub version: String,
    pub loader: usize,
    pub loader_version: String,
}

pub const FORM_FIELDS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prompt {
    Clone(String),
    Snapshot(String),
}

#[derive(Debug, Default)]
pub enum Overlay {
    #[default]
    None,
    Help(Page),
    Confirm {
        lines: Page,
        action: Box<Effect>,
    },
    Create(CreateForm),
    Prompt {
        kind: Prompt,
        input: String,
    },
    Snapshots {
        instance: String,
        list: List<SnapshotRow>,
    },
    Details {
        id: String,
        page: Page,
    },
    Plan(PlanView),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogSource {
    #[default]
    Launcher,
    Game,
}

impl LogSource {
    pub fn file(self) -> &'static str {
        match self {
            Self::Launcher => "rml-latest.log",
            Self::Game => "latest.log",
        }
    }
}

/// Length and time of a log, to skip reading one that did not change.
pub type Stamp = (u64, std::time::SystemTime);

#[derive(Debug, Default)]
pub struct Logs {
    pub source: LogSource,
    pub lines: Vec<String>,
    pub top: usize,
    pub left: usize,
    pub follow: bool,
    pub query: String,
    pub editing: bool,
    /// The line of the current search hit.
    pub found: Option<usize>,
    pub crash: Page,
    pub show_crash: bool,
    pub stamp: Option<Stamp>,
    pub loading: bool,
    pub instance: Option<String>,
}

#[derive(Debug, Default)]
pub struct Search {
    pub query: String,
    pub editing: bool,
    pub results: List<Hit>,
    /// The instance the results were filtered for.
    pub instance: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Effect {
    Quit,
    Redraw,
    /// Forget keys typed before a question was on screen.
    FlushInput,
    LoadInstances(u64),
    LoadMods(u64, String),
    Toggle(PathBuf),
    Remove(PathBuf),
    Create {
        name: String,
        version: String,
        loader: &'static str,
        loader_version: String,
    },
    Clone(String, String),
    Delete(String),
    Snapshot(String, String),
    LoadSnapshots(u64, String),
    Recover(String),
    PlanRollback(u64, String, u64),
    Rollback(String, u64),
    PlanUpgrade(u64, String),
    PlanInstall(u64, String, String),
    Apply(Option<Arc<UpgradePlan>>),
    Search {
        request: u64,
        query: String,
        game_version: String,
        loader: &'static str,
    },
    Details(u64, String),
    /// Drop the plan, search or details still being fetched.
    CancelFetch,
    CancelSearch,
    Play {
        name: String,
        offline: bool,
    },
    LoadLog(u64, String, LogSource, Option<Stamp>),
    Crash(u64, String),
}

pub type Outcome<T> = Result<T, String>;

#[derive(Debug)]
pub enum Reply {
    Instances(u64, Outcome<Vec<InstanceRow>>),
    Mods(u64, Outcome<Vec<ModRow>>),
    Search(u64, Outcome<Vec<Hit>>),
    Details(u64, Outcome<(String, Page)>),
    Plan(u64, Outcome<PlanView>),
    /// Snapshots, newest first, and whether a change was interrupted.
    Snapshots(u64, Outcome<(Vec<SnapshotRow>, bool)>),
    RollbackPlan(u64, Outcome<(String, u64, Vec<String>)>),
    Log(u64, Outcome<Option<(Vec<String>, Option<Stamp>)>>),
    Crash(u64, Vec<String>),
    Progress(String),
    JobDone(Outcome<String>),
}

/// The newest request of each kind; answers to older ones are ignored.
#[derive(Debug, Default)]
struct Requests {
    last: u64,
    instances: u64,
    mods: u64,
    search: u64,
    fetch: u64,
    log: u64,
    crash: u64,
}

#[derive(Debug, Default)]
pub struct Status {
    pub text: String,
    pub error: bool,
}

#[derive(Debug)]
pub struct App {
    pub screen: Screen,
    pub overlay: Overlay,
    pub instances: List<InstanceRow>,
    pub mods: List<ModRow>,
    mods_of: Option<String>,
    pub search: Search,
    pub logs: Logs,
    pub status: Status,
    /// The change being made; only one runs at a time.
    pub job: Option<String>,
    /// What is being fetched for an overlay.
    pub fetching: Option<String>,
    pub size: (u16, u16),
    pub spinner: usize,
    /// Select this instance when the list arrives.
    wanted: Option<String>,
    requests: Requests,
}

impl Default for App {
    fn default() -> Self {
        Self {
            screen: Screen::Instances,
            overlay: Overlay::None,
            instances: List::default(),
            mods: List::default(),
            mods_of: None,
            search: Search::default(),
            logs: Logs {
                follow: true,
                ..Logs::default()
            },
            status: Status::default(),
            job: None,
            fetching: None,
            size: (80, 24),
            spinner: 0,
            wanted: None,
            requests: Requests::default(),
        }
    }
}

fn edit(input: &mut String, key: KeyEvent) {
    match key.code {
        KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => input.clear(),
        KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) && !c.is_control() => {
            input.push(c)
        }
        KeyCode::Backspace => {
            input.pop();
        }
        _ => {}
    }
}

impl App {
    pub fn start(&mut self) -> Vec<Effect> {
        vec![self.load_instances()]
    }

    pub fn selected(&self) -> Option<&InstanceRow> {
        self.instances.current()
    }

    fn name(&self) -> Option<String> {
        self.selected().map(|row| row.name.clone())
    }

    /// Rows that fit in a list.
    pub fn page(&self) -> usize {
        usize::from(self.size.1).saturating_sub(5).max(1)
    }

    fn next(&mut self) -> u64 {
        self.requests.last += 1;
        self.requests.last
    }

    pub fn info(&mut self, text: impl Into<String>) {
        self.status = Status {
            text: text.into(),
            error: false,
        };
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.status = Status {
            text: text.into(),
            error: true,
        };
    }

    fn load_instances(&mut self) -> Effect {
        self.requests.instances = self.next();
        self.instances.loading = true;
        Effect::LoadInstances(self.requests.instances)
    }

    fn load_mods(&mut self) -> Vec<Effect> {
        let name = self.name();
        if self.mods_of != name {
            self.mods = List::default();
            self.mods_of.clone_from(&name);
        }
        let Some(name) = name else {
            return Vec::new();
        };
        self.requests.mods = self.next();
        self.mods.loading = true;
        vec![Effect::LoadMods(self.requests.mods, name)]
    }

    fn load_log(&mut self) -> Vec<Effect> {
        let Some(name) = self.logs.instance.clone() else {
            return Vec::new();
        };
        self.requests.log = self.next();
        self.logs.loading = true;
        vec![Effect::LoadLog(
            self.requests.log,
            name,
            self.logs.source,
            self.logs.stamp,
        )]
    }

    fn load_crash(&mut self) -> Vec<Effect> {
        let Some(name) = self.logs.instance.clone() else {
            return Vec::new();
        };
        self.requests.crash = self.next();
        self.logs.crash = Page {
            title: "Crash analysis of the last run".into(),
            lines: vec!["reading...".into()],
            scroll: 0,
        };
        vec![Effect::Crash(self.requests.crash, name)]
    }

    /// Reads the logs of the selected instance from the start.
    fn open_logs(&mut self) -> Vec<Effect> {
        let name = self.name();
        if self.logs.instance != name {
            self.logs = Logs {
                source: self.logs.source,
                follow: true,
                instance: name,
                ..Logs::default()
            };
        }
        self.logs.stamp = None;
        let mut effects = self.load_log();
        effects.extend(self.load_crash());
        effects
    }

    pub fn show(&mut self, screen: Screen) -> Vec<Effect> {
        self.screen = screen;
        // What was said about another screen is stale here
        if self.job.is_none() && self.fetching.is_none() {
            self.info("");
        }
        match screen {
            Screen::Instances => Vec::new(),
            Screen::Mods => self.load_mods(),
            Screen::Search => {
                if self.search.instance != self.name() {
                    self.search.instance = self.name();
                    self.search.results = List::default();
                    self.requests.search = self.next();
                }
                self.search.editing = self.search.results.items.is_empty();
                Vec::new()
            }
            Screen::Logs => self.open_logs(),
        }
    }

    /// Called a few times a second.
    pub fn tick(&mut self) -> Vec<Effect> {
        self.spinner = self.spinner.wrapping_add(1);
        if self.screen == Screen::Logs && self.logs.follow && !self.logs.loading {
            return self.load_log();
        }
        Vec::new()
    }

    /// After the game ran.
    pub fn played(&mut self, outcome: Outcome<String>) -> Vec<Effect> {
        match outcome {
            Ok(text) => self.info(text),
            Err(text) => self.error(text),
        }
        let mut effects = vec![self.load_instances()];
        if self.screen == Screen::Logs {
            effects.extend(self.open_logs());
        }
        effects
    }

    fn start_job(&mut self, what: impl Into<String>, effect: Effect) -> Vec<Effect> {
        if let Some(job) = &self.job {
            let text = format!("wait: {job} is still running");
            self.error(text);
            return Vec::new();
        }
        let what = what.into();
        self.info(what.clone());
        self.job = Some(what);
        vec![effect]
    }

    /// Starts to fetch something shown over the screen.
    fn fetch(&mut self, what: &str, effect: impl FnOnce(u64) -> Effect) -> Vec<Effect> {
        if let Some(job) = &self.job {
            let text = format!("wait: {job} is still running");
            self.error(text);
            return Vec::new();
        }
        self.requests.fetch = self.next();
        self.fetching = Some(what.into());
        self.info(format!("{what} (Esc cancels)"));
        vec![effect(self.requests.fetch)]
    }

    fn confirm(&mut self, title: &str, lines: Vec<String>, action: Effect) {
        self.overlay = Overlay::Confirm {
            lines: Page {
                title: title.into(),
                lines,
                scroll: 0,
            },
            action: Box::new(action),
        };
    }

    pub fn on_paste(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        match &mut self.overlay {
            Overlay::Create(form) => match form.field {
                0 => form.name.push_str(&text),
                1 => form.version.push_str(&text),
                3 => form.loader_version.push_str(&text),
                _ => {}
            },
            Overlay::Prompt { input, .. } => input.push_str(&text),
            Overlay::None if self.screen == Screen::Search && self.search.editing => {
                self.search.query.push_str(&text)
            }
            Overlay::None if self.screen == Screen::Logs && self.logs.editing => {
                self.logs.query.push_str(&text)
            }
            _ => {}
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            return vec![Effect::Quit];
        }
        if ctrl && key.code == KeyCode::Char('l') {
            return vec![Effect::Redraw];
        }
        if key.code == KeyCode::Esc && self.fetching.take().is_some() {
            self.requests.fetch = self.next();
            self.info("cancelled");
            return vec![Effect::CancelFetch];
        }
        if !matches!(self.overlay, Overlay::None) {
            return self.overlay_key(key);
        }
        if key.code == KeyCode::Esc && self.screen == Screen::Search && self.search.results.loading
        {
            self.requests.search = self.next();
            self.search.results.loading = false;
            self.info("search cancelled");
            return vec![Effect::CancelSearch];
        }
        if self.screen == Screen::Search && self.search.editing {
            return self.query_key(key);
        }
        if self.screen == Screen::Logs && self.logs.editing {
            match key.code {
                KeyCode::Enter => {
                    self.logs.editing = false;
                    self.find(true, true);
                }
                KeyCode::Esc => {
                    self.logs.editing = false;
                    self.logs.query.clear();
                }
                _ => edit(&mut self.logs.query, key),
            }
            return Vec::new();
        }
        if ctrl {
            return Vec::new();
        }
        let index = Screen::ALL.iter().position(|s| *s == self.screen);
        let index = index.unwrap_or(0);
        match key.code {
            KeyCode::Char('q') => vec![Effect::Quit],
            KeyCode::Char('?') => {
                self.overlay = Overlay::Help(super::ui::help());
                Vec::new()
            }
            KeyCode::Char(c @ '1'..='4') => self.show(Screen::ALL[c as usize - '1' as usize]),
            KeyCode::Tab => self.show(Screen::ALL[(index + 1) % 4]),
            KeyCode::BackTab => self.show(Screen::ALL[(index + 3) % 4]),
            KeyCode::Esc => {
                self.screen = Screen::Instances;
                Vec::new()
            }
            _ => match self.screen {
                Screen::Instances => self.instances_key(key.code),
                Screen::Mods => self.mods_key(key.code),
                Screen::Search => self.search_key(key.code),
                Screen::Logs => self.logs_key(key.code),
            },
        }
    }

    fn instances_key(&mut self, code: KeyCode) -> Vec<Effect> {
        let page = self.page();
        if self.instances.key(code, page) {
            return Vec::new();
        }
        if code == KeyCode::Char('R') {
            return vec![self.load_instances()];
        }
        if code == KeyCode::Char('n') {
            self.overlay = Overlay::Create(CreateForm::default());
            return Vec::new();
        }
        let Some(name) = self.name() else {
            return Vec::new();
        };
        match code {
            KeyCode::Enter => self.show(Screen::Mods),
            KeyCode::Char(c @ ('p' | 'P')) => {
                if let Some(job) = &self.job {
                    let text = format!("wait: {job} is still running");
                    self.error(text);
                    return Vec::new();
                }
                vec![Effect::Play {
                    name,
                    offline: c == 'P',
                }]
            }
            KeyCode::Char('c') => {
                self.overlay = Overlay::Prompt {
                    input: format!("{name}-copy"),
                    kind: Prompt::Clone(name),
                };
                Vec::new()
            }
            KeyCode::Char('s') => {
                self.overlay = Overlay::Prompt {
                    input: String::new(),
                    kind: Prompt::Snapshot(name),
                };
                Vec::new()
            }
            KeyCode::Char('d') => {
                self.confirm(
                    "Delete instance",
                    vec![format!("Delete '{name}' with all its worlds and mods?")],
                    Effect::Delete(name),
                );
                Vec::new()
            }
            KeyCode::Char('r') => {
                self.fetch("reading snapshots", |n| Effect::LoadSnapshots(n, name))
            }
            _ => Vec::new(),
        }
    }

    fn mods_key(&mut self, code: KeyCode) -> Vec<Effect> {
        let page = self.page();
        if self.mods.key(code, page) {
            return Vec::new();
        }
        match code {
            KeyCode::Char('R') => self.load_mods(),
            KeyCode::Char('u') => match self.name() {
                Some(name) => self.fetch("checking for upgrades", |n| Effect::PlanUpgrade(n, name)),
                None => Vec::new(),
            },
            KeyCode::Char(' ') | KeyCode::Enter => match self.mods.current() {
                Some(row) => {
                    let verb = if row.enabled { "disabling" } else { "enabling" };
                    let what = format!("{verb} {}", row.file);
                    let effect = Effect::Toggle(row.path.clone());
                    self.start_job(what, effect)
                }
                None => Vec::new(),
            },
            KeyCode::Char('d') => {
                if let Some(row) = self.mods.current() {
                    let lines = vec![
                        format!("Remove {}?", row.file),
                        "A copy stays next to it as *.removed.".into(),
                    ];
                    let action = Effect::Remove(row.path.clone());
                    self.confirm("Remove mod", lines, action);
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn query_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        match key.code {
            KeyCode::Esc => self.search.editing = false,
            KeyCode::Tab => return self.show(Screen::Logs),
            KeyCode::BackTab => return self.show(Screen::Mods),
            KeyCode::Enter => return self.run_search(),
            // The key that starts editing, pressed out of habit
            KeyCode::Char('/') if self.search.query.is_empty() => {}
            _ => edit(&mut self.search.query, key),
        }
        Vec::new()
    }

    fn run_search(&mut self) -> Vec<Effect> {
        let Some(row) = self.selected() else {
            self.error("create an instance first: results are filtered for it");
            return Vec::new();
        };
        let Some(loader) = row.loader else {
            let text = format!("'{}' has no mod loader, so no mod fits it", row.name);
            self.error(text);
            return Vec::new();
        };
        let game_version = row.version.clone();
        self.search.editing = false;
        self.search.results.loading = true;
        self.requests.search = self.next();
        self.info("searching Modrinth (Esc cancels)");
        vec![Effect::Search {
            request: self.requests.search,
            query: self.search.query.clone(),
            game_version,
            loader,
        }]
    }

    fn search_key(&mut self, code: KeyCode) -> Vec<Effect> {
        let page = self.page();
        if self.search.results.key(code, page) {
            return Vec::new();
        }
        match code {
            KeyCode::Char('/') => {
                self.search.editing = true;
                Vec::new()
            }
            KeyCode::Enter => match self.search.results.current() {
                Some(hit) => {
                    let id = hit.id.clone();
                    self.fetch("fetching details", |n| Effect::Details(n, id))
                }
                None => Vec::new(),
            },
            KeyCode::Char('i') => match self.search.results.current() {
                Some(hit) => {
                    let id = hit.id.clone();
                    self.plan_install(id)
                }
                None => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn plan_install(&mut self, project: String) -> Vec<Effect> {
        match self.name() {
            Some(name) => self.fetch("planning the installation", |n| {
                Effect::PlanInstall(n, name, project)
            }),
            None => Vec::new(),
        }
    }

    /// Moves to the next or previous line with the query; `here` also takes the current one.
    fn find(&mut self, forward: bool, here: bool) {
        let query = self.logs.query.to_lowercase();
        let len = self.logs.lines.len();
        if query.is_empty() || len == 0 {
            return;
        }
        let from = self.logs.found.unwrap_or(self.logs.top).min(len - 1);
        let start = usize::from(!here);
        let found = (start..=len)
            .map(|step| {
                let step = step % len;
                if forward {
                    (from + step) % len
                } else {
                    (from + len - step) % len
                }
            })
            .find(|&i| self.logs.lines[i].to_lowercase().contains(&query));
        self.logs.found = found;
        match found {
            Some(line) => {
                self.logs.follow = false;
                self.logs.top = line.saturating_sub(self.page() / 2);
                self.info(format!("line {} of {len}", line + 1));
            }
            None => {
                let text = format!("'{}' not found", self.logs.query);
                self.error(text);
            }
        }
    }

    /// The first line when the end of the log is on screen.
    fn bottom(&self) -> usize {
        self.logs.lines.len().saturating_sub(self.page())
    }

    fn logs_key(&mut self, code: KeyCode) -> Vec<Effect> {
        let page = self.page();
        match code {
            KeyCode::Char('c') => {
                self.logs.show_crash = !self.logs.show_crash;
                return Vec::new();
            }
            KeyCode::Char('R') => return self.open_logs(),
            _ => {}
        }
        if self.logs.show_crash {
            self.logs.crash.key(code, page);
            return Vec::new();
        }
        let len = self.bottom() + 1;
        if let Some(to) = moved(code, self.logs.top.min(len - 1), page, len) {
            self.logs.top = to;
            self.logs.follow = matches!(code, KeyCode::End | KeyCode::Char('G'));
            self.logs.found = None;
            return Vec::new();
        }
        match code {
            KeyCode::Left | KeyCode::Char('h') => {
                self.logs.left = self.logs.left.saturating_sub(16)
            }
            KeyCode::Right | KeyCode::Char('l') => {
                self.logs.left = self.logs.left.saturating_add(16).min(4096)
            }
            KeyCode::Char('f') => {
                self.logs.follow = !self.logs.follow;
                if self.logs.follow {
                    self.logs.top = self.bottom();
                }
            }
            KeyCode::Char('/') => {
                self.logs.editing = true;
                self.logs.query.clear();
                self.logs.found = None;
            }
            KeyCode::Char('n') => self.find(true, false),
            KeyCode::Char('N') => self.find(false, false),
            KeyCode::Char('s') => {
                self.logs.source = match self.logs.source {
                    LogSource::Launcher => LogSource::Game,
                    LogSource::Game => LogSource::Launcher,
                };
                self.logs.stamp = None;
                self.logs.lines.clear();
                self.logs.found = None;
                self.logs.follow = true;
                return self.load_log();
            }
            _ => {}
        }
        Vec::new()
    }

    fn overlay_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let page = self.page();
        let code = key.code;
        match std::mem::take(&mut self.overlay) {
            Overlay::None => Vec::new(),
            Overlay::Help(mut help) => {
                if help.key(code, page) {
                    self.overlay = Overlay::Help(help);
                }
                Vec::new()
            }
            Overlay::Confirm { mut lines, action } => match code {
                KeyCode::Char('y' | 'Y') => {
                    let title = lines.title.to_lowercase();
                    self.start_job(title, *action)
                }
                KeyCode::Char('n' | 'N' | 'q') | KeyCode::Esc => {
                    self.info("nothing was changed");
                    Vec::new()
                }
                _ => {
                    lines.key(code, page);
                    self.overlay = Overlay::Confirm { lines, action };
                    Vec::new()
                }
            },
            Overlay::Create(form) => self.form_key(form, key),
            Overlay::Prompt { kind, mut input } => match code {
                KeyCode::Esc => Vec::new(),
                KeyCode::Enter => match kind {
                    Prompt::Snapshot(name) => self
                        .start_job(format!("saving a snapshot of {name}"), {
                            Effect::Snapshot(name, input)
                        }),
                    Prompt::Clone(source) => {
                        if input.is_empty() {
                            self.overlay = Overlay::Prompt {
                                kind: Prompt::Clone(source),
                                input,
                            };
                            return Vec::new();
                        }
                        let what = format!("copying {source} to {input}");
                        let target = input.clone();
                        let effects = self.start_job(what, Effect::Clone(source, input));
                        if !effects.is_empty() {
                            self.wanted = Some(target);
                        }
                        effects
                    }
                },
                _ => {
                    edit(&mut input, key);
                    self.overlay = Overlay::Prompt { kind, input };
                    Vec::new()
                }
            },
            Overlay::Snapshots { instance, mut list } => match code {
                KeyCode::Esc | KeyCode::Char('q') => Vec::new(),
                KeyCode::Enter => match list.current() {
                    Some(row) => {
                        let id = row.id;
                        self.fetch("comparing with the snapshot", |n| {
                            Effect::PlanRollback(n, instance, id)
                        })
                    }
                    None => Vec::new(),
                },
                _ => {
                    list.key(code, page);
                    self.overlay = Overlay::Snapshots { instance, list };
                    Vec::new()
                }
            },
            Overlay::Details { id, page: mut text } => match code {
                KeyCode::Esc | KeyCode::Char('q') => Vec::new(),
                KeyCode::Char('i') => self.plan_install(id),
                _ => {
                    text.key(code, page);
                    self.overlay = Overlay::Details { id, page: text };
                    Vec::new()
                }
            },
            Overlay::Plan(mut view) => match code {
                KeyCode::Char('y' | 'Y') if !view.empty && !view.blocked => {
                    self.start_job("applying the changes", Effect::Apply(view.plan))
                }
                KeyCode::Esc | KeyCode::Char('n' | 'N' | 'q') => {
                    self.info("nothing was changed");
                    Vec::new()
                }
                _ => {
                    view.page.key(code, page);
                    self.overlay = Overlay::Plan(view);
                    Vec::new()
                }
            },
        }
    }

    fn form_key(&mut self, mut form: CreateForm, key: KeyEvent) -> Vec<Effect> {
        match key.code {
            KeyCode::Esc => return Vec::new(),
            KeyCode::Tab | KeyCode::Down => form.field = (form.field + 1) % FORM_FIELDS,
            KeyCode::BackTab | KeyCode::Up => {
                form.field = (form.field + FORM_FIELDS - 1) % FORM_FIELDS
            }
            KeyCode::Left if form.field == 2 => {
                form.loader = (form.loader + LOADERS.len() - 1) % LOADERS.len()
            }
            KeyCode::Right | KeyCode::Char(' ') if form.field == 2 => {
                form.loader = (form.loader + 1) % LOADERS.len()
            }
            KeyCode::Enter => {
                if form.name.is_empty() || form.version.trim().is_empty() {
                    self.error("a name and a Minecraft version are required");
                } else {
                    let effects = self.start_job(
                        format!("creating {}", form.name),
                        Effect::Create {
                            name: form.name.clone(),
                            version: form.version.trim().to_string(),
                            loader: LOADERS[form.loader.min(LOADERS.len() - 1)],
                            loader_version: form.loader_version.trim().to_string(),
                        },
                    );
                    if !effects.is_empty() {
                        self.wanted = Some(form.name);
                        return effects;
                    }
                }
            }
            _ => match form.field {
                0 => edit(&mut form.name, key),
                1 => edit(&mut form.version, key),
                3 => edit(&mut form.loader_version, key),
                _ => {}
            },
        }
        self.overlay = Overlay::Create(form);
        Vec::new()
    }

    /// Takes the result of a fetch if it is still wanted.
    fn fetched<T>(&mut self, request: u64, result: Outcome<T>) -> Option<T> {
        if request != self.requests.fetch {
            return None;
        }
        self.fetching = None;
        match result {
            Ok(value) => {
                self.info("");
                Some(value)
            }
            Err(e) => {
                self.error(e);
                None
            }
        }
    }

    pub fn on_reply(&mut self, reply: Reply) -> Vec<Effect> {
        match reply {
            Reply::Instances(request, result) if request == self.requests.instances => {
                self.instances.loading = false;
                match result {
                    Ok(rows) => {
                        let keep = self.wanted.take().or_else(|| self.name());
                        let at = rows.iter().position(|r| Some(&r.name) == keep.as_ref());
                        let fallback = self.instances.selected;
                        self.instances.items = rows;
                        self.instances.select(at.unwrap_or(fallback));
                        if self.screen == Screen::Mods {
                            return self.load_mods();
                        }
                    }
                    Err(e) => self.error(e),
                }
            }
            Reply::Mods(request, result) if request == self.requests.mods => {
                self.mods.loading = false;
                match result {
                    Ok(rows) => {
                        self.mods.items = rows;
                        self.mods.select(self.mods.selected);
                    }
                    Err(e) => self.error(e),
                }
            }
            Reply::Search(request, result) if request == self.requests.search => {
                self.search.results.loading = false;
                match result {
                    Ok(hits) => {
                        self.info(format!("{} results", hits.len()));
                        self.search.results.items = hits;
                        self.search.results.selected = 0;
                    }
                    Err(e) => self.error(e),
                }
            }
            Reply::Details(request, result) => {
                if let Some((id, page)) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None)
                {
                    self.overlay = Overlay::Details { id, page };
                }
            }
            Reply::Plan(request, result) => {
                if let Some(view) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None | Overlay::Details { .. })
                {
                    self.overlay = Overlay::Plan(view);
                    return vec![Effect::FlushInput];
                }
            }
            Reply::Snapshots(request, result) => {
                if let Some((rows, pending)) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None)
                    && let Some(instance) = self.name()
                {
                    if pending {
                        self.confirm(
                            "Undo interrupted change",
                            vec![
                                format!("A change of '{instance}' did not finish."),
                                "Restore the state from before it?".into(),
                            ],
                            Effect::Recover(instance),
                        );
                        return vec![Effect::FlushInput];
                    } else if rows.is_empty() {
                        self.info(format!("no snapshots of '{instance}'; s makes one"));
                    } else {
                        let list = List {
                            items: rows,
                            ..List::default()
                        };
                        self.overlay = Overlay::Snapshots { instance, list };
                    }
                }
            }
            Reply::RollbackPlan(request, result) => {
                if let Some((instance, id, changes)) = self.fetched(request, result)
                    && matches!(self.overlay, Overlay::None)
                {
                    if changes.is_empty() {
                        self.info(format!("'{instance}' already matches snapshot {id}"));
                    } else {
                        let mut lines = vec![
                            format!("Roll '{instance}' back to snapshot {id}?"),
                            "".into(),
                        ];
                        lines.extend(changes);
                        self.confirm("Roll back", lines, Effect::Rollback(instance, id));
                        return vec![Effect::FlushInput];
                    }
                }
            }
            Reply::Log(request, result) if request == self.requests.log => {
                self.logs.loading = false;
                match result {
                    Ok(Some((lines, stamp))) => {
                        self.logs.lines = lines;
                        self.logs.stamp = stamp;
                        let bottom = self.bottom();
                        if self.logs.follow {
                            self.logs.top = bottom;
                        } else {
                            self.logs.top = self.logs.top.min(bottom);
                        }
                        self.logs.found = self.logs.found.filter(|&i| i < self.logs.lines.len());
                    }
                    Ok(None) => {}
                    Err(e) => self.error(e),
                }
            }
            Reply::Crash(request, lines) if request == self.requests.crash => {
                self.logs.crash.lines = lines;
                self.logs.crash.scroll = 0;
            }
            Reply::Progress(text) => {
                if self.job.is_some() {
                    self.info(text);
                }
            }
            Reply::JobDone(result) => {
                self.job = None;
                match result {
                    Ok(text) => self.info(text),
                    Err(e) => {
                        self.wanted = None;
                        self.error(e)
                    }
                }
                return vec![self.load_instances()];
            }
            _ => {}
        }
        Vec::new()
    }
}
