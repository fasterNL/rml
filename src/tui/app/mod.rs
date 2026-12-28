//! The state of the interface and how keys and results change it. Nothing here
//! does input or output: the work to do is returned as [`Effect`]s.

mod accounts;
mod commands;
mod content;
mod curseforge;
#[cfg(feature = "discord")]
mod discord;
#[cfg(feature = "server")]
mod hosting;
mod library;
pub mod list;
mod logs;
mod modrinth;
mod overlay;
mod replies;
mod settings;
mod terminal;
mod types;
mod versions;

use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::background::BackgroundEffect;
use super::form::{Context, Invocation, Spec};

pub use accounts::{AccountTab, Accounts};
pub use commands::Console;
#[cfg(feature = "discord")]
pub use discord::*;
pub use curseforge::{PlanRequest, Planned, Site};
#[cfg(feature = "server")]
pub use hosting::*;
pub use list::{List, Row};
pub use logs::Logs;
pub use modrinth::Search;
pub use terminal::Terminal;
pub use types::*;
pub use versions::{VersionTab, Versions};

/// The newest request of each kind; answers to older ones are ignored.
#[derive(Debug, Default)]
struct Requests {
    last: u64,
    library: u64,
    content: u64,
    search: u64,
    suggest: u64,
    versions: u64,
    loaders: u64,
    java: u64,
    accounts: u64,
    site: u64,
    skins: u64,
    settings: u64,
    sizes: u64,
    fetch: u64,
    log: u64,
    crash: u64,
}

#[derive(Debug, Default)]
pub struct Status {
    pub text: String,
    pub error: bool,
}

/// A row of the library to select once it is listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wanted {
    Named(TargetKind, String),
    Directory(PathBuf),
}

/// What both a flag and the Settings screen can turn on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Switches {
    pub offline: bool,
    pub no_images: bool,
}

/// What the command line asks for.
#[derive(Debug, Default)]
pub struct Start {
    pub screen: Option<Screen>,
    pub target: Option<Wanted>,
    pub query: Option<String>,
    pub offline: bool,
    pub no_images: bool,
    /// What `tui.json` holds; the flags above win for this run.
    pub stored: Switches,
    /// The instances directory that was asked for and is not there.
    pub missing: Option<PathBuf>,
}

#[derive(Debug)]
pub struct App {
    pub screen: Screen,
    pub overlay: Overlay,
    pub library: List<LibraryRow>,
    pub content: List<ContentRow>,
    pub kind: ContentKind,
    /// What the content was read for.
    content_of: Option<(Target, ContentKind)>,
    pub search: Search,
    pub versions: Versions,
    pub accounts: Accounts,
    pub logs: Logs,
    pub settings: List<SettingRow>,
    /// What the data directories take, by the key of their setting.
    pub sizes: Vec<(&'static str, rmlib::core::dir_size::DirSize)>,
    /// Sizes are still being counted.
    pub counting: bool,
    pub commands: List<Spec>,
    #[cfg(feature = "server")]
    pub hosting: Hosting,
    pub console: Console,
    pub terminal: Option<Terminal>,
    pub status: Status,
    /// The change being made; only one runs at a time.
    pub job: Option<String>,
    /// What is being fetched for an overlay.
    pub fetching: Option<String>,
    pub size: (u16, u16),
    pub spinner: usize,
    pub animation: usize,
    pub theme_index: usize,
    pub background_effect: BackgroundEffect,
    background_override: Option<BackgroundEffect>,
    pub offline: bool,
    flags: Switches,
    stored: Switches,
    wanted: Option<Wanted>,
    /// The library was read once.
    started: bool,
    query: Option<String>,
    requests: Requests,
}

impl Default for App {
    fn default() -> Self {
        Self {
            screen: Screen::Library,
            overlay: Overlay::None,
            library: List::default(),
            content: List::default(),
            kind: ContentKind::default(),
            content_of: None,
            search: Search::default(),
            versions: Versions::default(),
            accounts: Accounts::default(),
            logs: Logs::default(),
            settings: List::default(),
            sizes: Vec::new(),
            counting: false,
            commands: List::default(),
            #[cfg(feature = "server")]
            hosting: Hosting::default(),
            console: Console::default(),
            terminal: None,
            status: Status::default(),
            job: None,
            fetching: None,
            size: (80, 24),
            spinner: 0,
            animation: 0,
            theme_index: 0,
            background_effect: BackgroundEffect::default(),
            background_override: None,
            offline: false,
            flags: Switches::default(),
            stored: Switches::default(),
            wanted: None,
            started: false,
            query: None,
            requests: Requests::default(),
        }
    }
}

impl App {
    pub fn start(&mut self, start: Start) -> Vec<Effect> {
        self.flags = Switches {
            offline: start.offline,
            no_images: start.no_images,
        };
        self.stored = start.stored;
        self.offline = self.flags.offline || self.stored.offline;
        self.wanted = start.target;
        self.screen = match (start.screen, &start.query) {
            (Some(screen), _) => screen,
            (None, Some(_)) => Screen::Modrinth,
            (None, None) => Screen::Library,
        };
        self.query = start.query;
        #[cfg(feature = "server")]
        self.hosting_start();
        if let Some(dir) = start.missing {
            let lines = vec![
                format!("{} does not exist.", dir.display()),
                "Create it as an empty instances directory?".into(),
            ];
            self.confirm("Create directory", lines, Effect::MakeDirectory(dir));
        }
        vec![self.load_library()]
    }

    pub fn images_shown(&self) -> bool {
        !(self.flags.no_images || self.stored.no_images)
    }

    pub fn selected(&self) -> Option<&LibraryRow> {
        self.library.current()
    }

    pub fn target(&self) -> Option<&Target> {
        self.selected().map(|row| &row.target)
    }

    /// Name of the selected instance.
    fn instance(&self) -> Option<String> {
        self.target()
            .filter(|t| t.kind == TargetKind::Instance)
            .map(|t| t.name.clone())
    }

    /// Rows of the screen used by the tabs, the target and the two lines below.
    pub fn chrome(&self) -> u16 {
        if self.size.1 >= 14 { 4 } else { 3 }
    }

    /// Whether lists have two lines a row and pictures.
    pub fn cards(&self) -> bool {
        self.size.1 >= 18 && self.size.0 >= 60
    }

    /// Lines of text that fit in a full panel.
    pub fn page(&self) -> usize {
        usize::from(self.size.1.saturating_sub(self.chrome() + 2)).max(1)
    }

    /// Rows that fit in a list.
    fn rows(&self) -> usize {
        if self.cards() {
            (self.page() / 2).max(1)
        } else {
            self.page()
        }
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

    pub fn busy(&self) -> bool {
        self.job.is_some()
            || self.fetching.is_some()
            || self.search.results.loading
            || match self.screen {
                Screen::Library => self.library.loading,
                Screen::Content => self.content.loading,
                Screen::Versions => self.versions.loading(),
                Screen::Accounts => self.accounts.loading(),
                #[cfg(feature = "server")]
                Screen::Hosting => self.hosting.list.loading,
                _ => false,
            }
    }

    /// Whether letters are text now.
    pub fn typing(&self) -> bool {
        match &self.overlay {
            Overlay::None => match self.screen {
                Screen::Library => self.library.editing,
                Screen::Content => self.content.editing,
                Screen::Modrinth => self.search.editing,
                Screen::Versions => self.versions.editing(),
                Screen::Accounts => self.accounts.editing(),
                Screen::Logs => self.logs.editing,
                Screen::Settings => false,
                Screen::Commands => self.commands.editing,
                #[cfg(feature = "server")]
                Screen::Hosting => {
                    self.hosting.console.editing
                        || self.hosting.focus && self.hosting.tab == HostTab::Console
                }
            },
            Overlay::Prompt { .. } | Overlay::Form(_) | Overlay::Filters(_) => true,
            #[cfg(feature = "discord")]
            Overlay::Discord(_) => true,
            _ => false,
        }
    }

    pub fn show(&mut self, screen: Screen) -> Vec<Effect> {
        // It was asked for with the target of the other screen
        if self.screen != screen && self.fetching.take().is_some() {
            self.requests.fetch = self.next();
        }
        self.screen = screen;
        // What was said about another screen is stale here
        if self.job.is_none() && self.fetching.is_none() {
            self.info("");
        }
        // Choosing an instance ends searching for a server
        #[cfg(feature = "server")]
        if matches!(screen, Screen::Library | Screen::Content) {
            self.search.server = None;
        }
        match screen {
            Screen::Library => Vec::new(),
            Screen::Content => self.load_content(),
            Screen::Modrinth => self.open_search(),
            Screen::Versions => self.open_versions(),
            Screen::Accounts => self.open_accounts(),
            Screen::Logs => self.open_logs(),
            Screen::Settings => self.load_settings(),
            Screen::Commands => self.open_commands(),
            #[cfg(feature = "server")]
            Screen::Hosting => self.open_hosting(),
        }
    }

    /// Reads again what a change may have touched.
    fn reload(&mut self) -> Vec<Effect> {
        let mut effects = vec![self.load_library()];
        #[cfg(feature = "server")]
        {
            effects.extend(self.list_servers());
            effects.extend(self.read_world());
            effects.extend(self.read_content());
        }
        effects.extend(match self.screen {
            Screen::Versions => self.reload_versions(),
            Screen::Accounts => self.reload_accounts(),
            Screen::Logs => self.open_logs(),
            Screen::Settings => self.load_settings(),
            // Content follows the library
            _ => Vec::new(),
        });
        effects
    }

    /// Called a few times a second.
    pub fn tick(&mut self) -> Vec<Effect> {
        self.spinner = self.spinner.wrapping_add(1);
        let mut effects = Vec::new();
        if self.screen == Screen::Logs && self.logs.follow && !self.logs.loading {
            effects = self.load_log();
        }
        #[cfg(feature = "server")]
        effects.extend(self.hosting_tick());
        effects
    }

    /// After the game or a command that asks questions ended.
    pub fn returned(&mut self, outcome: Outcome<String>) -> Vec<Effect> {
        self.job = None;
        if let Some(terminal) = &mut self.terminal {
            terminal.outcome = Some(outcome.clone());
        }
        match outcome {
            Ok(text) => self.info(text),
            Err(text) => self.error(text),
        }
        self.reload()
    }

    /// Whether nothing else is being changed; says so if not.
    fn free(&mut self) -> bool {
        if let Some(job) = &self.job {
            let text = format!("wait: {job} is still running");
            self.error(text);
            return false;
        }
        true
    }

    fn start_job(&mut self, what: impl Into<String>, effect: Effect) -> Vec<Effect> {
        if !self.free() {
            return Vec::new();
        }
        let what = what.into();
        self.info(what.clone());
        self.job = Some(what);
        vec![effect]
    }

    /// Starts to fetch something shown over the screen.
    fn fetch(&mut self, what: &str, effect: impl FnOnce(u64) -> Effect) -> Vec<Effect> {
        if !self.free() {
            return Vec::new();
        }
        self.requests.fetch = self.next();
        self.fetching = Some(what.into());
        self.info(format!("{what} (Esc cancels)"));
        vec![effect(self.requests.fetch)]
    }

    fn confirm(&mut self, title: &str, lines: Vec<String>, action: Effect) {
        self.overlay = Overlay::Confirm {
            lines: Page::new(title, lines),
            action: Box::new(action),
            back: Box::default(),
        };
    }

    /// Runs a command in the background and shows its output.
    fn exec(&mut self, invocation: Invocation) -> Vec<Effect> {
        let what = invocation.shown.clone();
        let effects = self.start_job(what.clone(), Effect::Exec(invocation));
        if !effects.is_empty() {
            self.console = Console::new(what);
            // The last one is what ! shows
            self.terminal = None;
            self.overlay = Overlay::Console;
        }
        effects
    }

    /// Does what was confirmed or needs no question.
    fn launch(&mut self, title: &str, effect: Effect) -> Vec<Effect> {
        match effect {
            Effect::Exec(invocation) => self.exec(invocation),
            Effect::Terminal(invocation, name) => self.open_terminal(invocation, name),
            Effect::Quit => vec![Effect::Quit],
            // These are not jobs: nothing waits for them
            #[cfg(feature = "server")]
            Effect::Host(HostEffect::Run(name, action)) => self.run_server(name, action),
            #[cfg(feature = "server")]
            Effect::Host(HostEffect::Join(address)) => self.play(false, Some(("server", &address))),
            effect => self.start_job(title.to_lowercase(), effect),
        }
    }

    /// What the open form wants to know for its suggestions, asked once.
    pub fn suggest(&mut self) -> Option<Effect> {
        let dir = self.target().map(|t| t.dir.clone());
        let offline = self.offline;
        let (Overlay::Form(form) | Overlay::Filters(form)) = &mut self.overlay else {
            return None;
        };
        let ask = form.ask(dir, offline)?;
        self.requests.suggest = self.next();
        Some(Effect::Suggest(self.requests.suggest, Box::new(ask)))
    }

    /// What the forms are filled in with.
    pub fn context(&self) -> Context {
        let target = self.target();
        let row = self.content.current();
        let on_worlds = self.kind.is_worlds();
        let same = |t: &Target| self.content_of.as_ref().is_some_and(|c| c.0 == *t);
        let row = row.filter(|_| target.is_some_and(same));
        #[cfg(feature = "server")]
        let content_server = match self.screen {
            Screen::Hosting => self.server().and_then(|r| {
                let kind = hosting::content_dir(r.content)?;
                Some((r.name.clone(), kind))
            }),
            Screen::Modrinth => self
                .search
                .server
                .as_ref()
                .map(|s| (s.name.clone(), s.content.dir())),
            _ => None,
        };
        Context {
            #[cfg(feature = "server")]
            content_server,
            #[cfg(feature = "server")]
            server: self
                .server()
                .filter(|r| r.found.is_none())
                .map(|r| r.name.clone()),
            #[cfg(feature = "server")]
            server_icon: self.server().and_then(|r| r.icon.clone()),
            #[cfg(feature = "server")]
            server_core: self
                .server()
                .filter(|r| r.broken.is_none() && r.found.is_none())
                .map(|r| (r.version.clone(), r.core.as_str().into(), r.chosen.clone())),
            instance: self.instance(),
            game_dir: target.map(|t| t.dir.clone()),
            version: match self.screen {
                Screen::Versions => self.versions.game.current().map(|v| v.id.clone()),
                _ => None,
            }
            .or_else(|| target.and_then(|t| t.version.clone())),
            loader: target.and_then(|t| t.loader).map(str::to_string),
            file: row
                .filter(|_| !on_worlds)
                .map(|r| (self.kind.group(), r.path.clone())),
            world: row.filter(|_| on_worlds).map(|r| r.file.clone()),
            project: self.search.selected(Site::Modrinth),
            curseforge_project: self.search.selected(Site::CurseForge),
            skin: self.accounts.skin(),
            runtime: self.versions.java.current().map(|j| j.name.clone()),
            account: self
                .accounts
                .profiles
                .current()
                .map(|a| (a.provider, a.name.clone())),
            settings: target
                .filter(|t| t.kind == TargetKind::Instance)
                .and_then(|t| self.library.all().iter().find(|r| r.target == *t))
                .map(|r| r.settings.clone())
                .unwrap_or_default(),
        }
    }

    pub fn on_paste(&mut self, text: &str) -> Vec<Effect> {
        if matches!(self.overlay, Overlay::Terminal) {
            return self.terminal_paste(text);
        }
        let typing = self.typing();
        match &mut self.overlay {
            Overlay::Prompt { input, .. } => input.insert(text),
            Overlay::Form(form) | Overlay::Filters(form) => form.paste(text),
            #[cfg(feature = "discord")]
            Overlay::Discord(view) => view.paste(text),
            Overlay::None if typing => match self.screen {
                Screen::Library => self.library.paste(text),
                Screen::Content => self.content.paste(text),
                Screen::Modrinth => self.search.query.insert(text),
                Screen::Versions => self.versions.paste(text),
                Screen::Accounts => self.accounts.paste(text),
                Screen::Logs => self.logs.query.insert(text),
                Screen::Settings => {}
                Screen::Commands => self.commands.paste(text),
                #[cfg(feature = "server")]
                Screen::Hosting if self.hosting.console.editing => {
                    self.hosting.console.query.insert(text)
                }
                #[cfg(feature = "server")]
                Screen::Hosting => self.hosting.input.insert(text),
            },
            _ => {}
        }
        Vec::new()
    }

    pub fn on_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let mut effects = self.press(key);
        // Nobody waits for the sizes on another screen
        if self.screen != Screen::Settings && self.counting {
            self.counting = false;
            self.requests.sizes = self.next();
            effects.push(Effect::CancelSizes);
        }
        effects
    }

    fn press(&mut self, key: KeyEvent) -> Vec<Effect> {
        if matches!(self.overlay, Overlay::Terminal) {
            return self.terminal_key(key);
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            return self.quit();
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
        if key.code == KeyCode::Esc
            && self.screen == Screen::Modrinth
            && self.search.results.loading
        {
            self.requests.search = self.next();
            self.search.results.loading = false;
            self.info("search cancelled");
            return vec![Effect::CancelSearch];
        }
        let index = self.screen.index();
        let count = Screen::ALL.len();
        // Also while a query is typed
        match key.code {
            KeyCode::Tab => return self.show(Screen::ALL[(index + 1) % count]),
            KeyCode::BackTab => return self.show(Screen::ALL[(index + count - 1) % count]),
            _ => {}
        }
        if !self.typing() {
            if ctrl {
                return Vec::new();
            }
            match key.code {
                KeyCode::Char('q') => return self.quit(),
                KeyCode::Char('?') => {
                    self.overlay = Overlay::Help(super::ui::help(self.screen));
                    return Vec::new();
                }
                KeyCode::Char('!') => {
                    if self.terminal.is_some() {
                        self.overlay = Overlay::Terminal;
                    } else if self.console.title.is_empty() {
                        self.info("no command was run yet");
                    } else {
                        self.overlay = Overlay::Console;
                    }
                    return Vec::new();
                }
                KeyCode::Char('C') => {
                    self.theme_index = (self.theme_index + 1) % super::ui::theme_count();
                    self.info(format!(
                        "theme: {}",
                        super::ui::theme_name(self.theme_index)
                    ));
                    return Vec::new();
                }
                KeyCode::Char('B') => {
                    self.toggle_background();
                    return Vec::new();
                }
                KeyCode::Char(c @ '1'..='9') => {
                    if let Some(&screen) = Screen::ALL.get(c as usize - '1' as usize) {
                        return self.show(screen);
                    }
                }
                _ => {}
            }
        }
        match self.screen {
            Screen::Library => self.library_key(key),
            Screen::Content => self.content_key(key),
            Screen::Modrinth => self.modrinth_key(key),
            Screen::Versions => self.versions_key(key),
            Screen::Accounts => self.accounts_key(key),
            Screen::Logs => self.logs_key(key),
            Screen::Settings => self.settings_key(key),
            Screen::Commands => self.commands_key(key),
            #[cfg(feature = "server")]
            Screen::Hosting => self.hosting_key(key),
        }
    }

    /// What the keys do that a screen has no use for.
    fn other_key(&mut self, code: KeyCode) -> Vec<Effect> {
        if code == KeyCode::Esc {
            #[cfg(feature = "server")]
            {
                self.search.server = None;
            }
            self.screen = Screen::Library;
        }
        Vec::new()
    }
}
