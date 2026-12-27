//! Searching Modrinth or CurseForge and installing from them.

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rmlib::extra::curseforge::MAX_RESULTS;
use rmlib::extra::modrinth::compatible_loaders;

use super::super::form::{Form, Invocation};
use super::super::input::Input;
#[cfg(feature = "server")]
use super::hosting::{HostEffect, HostRow};
use super::*;

/// The project types, as `modrinth search --type` names them.
pub const KINDS: &[&str] = &[
    "mod",
    "modpack",
    "resourcepack",
    "shader",
    "datapack",
    "plugin",
    "world",
];

/// A server of one's own that is searched for, instead of the selection.
#[cfg(feature = "server")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerTarget {
    pub name: String,
    pub dir: std::path::PathBuf,
    pub version: String,
    pub core: rmlib::extra::server::ServerCore,
    /// What it loads, of a loader that is known.
    pub content: rmlib::extra::server::ServerContent,
}

#[cfg(feature = "server")]
impl ServerTarget {
    pub fn of(row: &HostRow) -> Option<Self> {
        super::hosting::content_dir(row.content)?;
        let content = row.content.filter(|c| !c.loaders().is_empty())?;
        Some(Self {
            name: row.name.clone(),
            dir: row.dir.clone(),
            version: row.version.clone(),
            core: row.core,
            content,
        })
    }

    /// The type of project it takes.
    pub fn kind(&self) -> &'static str {
        match self.content.dir() {
            "plugins" => "plugin",
            _ => "mod",
        }
    }

    /// Its loaders, as a list of words.
    fn loaders(&self) -> String {
        self.content.loaders().join(" ")
    }
}

#[derive(Debug, Default)]
pub struct Search {
    pub query: Input,
    pub editing: bool,
    pub results: List<Hit>,
    pub total: u64,
    pub filters: SearchRequest,
    /// The filters were chosen, and do not follow the target any more.
    chosen: bool,
    /// What the results are for.
    of: Option<Target>,
    asked: bool,
    #[cfg(feature = "server")]
    pub server: Option<ServerTarget>,
    #[cfg(feature = "server")]
    of_server: Option<ServerTarget>,
}

impl Search {
    pub fn selected(&self, site: Site) -> Option<String> {
        let hit = self.results.current().filter(|hit| hit.site == site);
        hit.map(|hit| hit.id.clone())
    }

    pub fn set_kind(&mut self, kind: &str) {
        if self.filters.kind != kind {
            self.filters.kind = kind.into();
            self.stale();
        }
    }

    fn stale(&mut self) {
        self.results = List::default();
        self.asked = false;
        self.filters.page = 1;
    }

    fn change_site(&mut self, site: Site) {
        self.filters = SearchRequest {
            site,
            kind: std::mem::take(&mut self.filters.kind),
            ..SearchRequest::default()
        };
        self.chosen = false;
        self.stale();
    }

    pub fn pages(&self) -> u32 {
        let limit = u64::from(self.filters.limit.max(1));
        let total = match self.filters.site {
            Site::Modrinth => self.total,
            Site::CurseForge => self.total.min(MAX_RESULTS.into()),
        };
        u32::try_from(total.div_ceil(limit))
            .unwrap_or(u32::MAX)
            .max(1)
    }

    fn follow(&mut self, target: Option<&Target>) {
        let filters = &mut self.filters;
        if filters.kind.is_empty() {
            filters.kind = "mod".into();
        }
        filters.limit = if filters.limit == 0 {
            50
        } else {
            filters.limit
        };
        filters.page = filters.page.max(1);
        if self.chosen {
            return;
        }
        #[cfg(feature = "server")]
        if let Some(server) = &self.server {
            filters.game_version.clone_from(&server.version);
            filters.loader = if filters.kind == server.kind() {
                server.loaders()
            } else {
                String::new()
            };
            return;
        }
        let version = target.and_then(|t| t.version.clone());
        filters.game_version = version.unwrap_or_default();
        // Other projects do not depend on a mod loader
        let loader = target
            .and_then(|t| t.loader)
            .filter(|_| filters.kind == "mod");
        // With those whose mods it runs too
        filters.loader = loader
            .map(|l| compatible_loaders(l).join(" "))
            .unwrap_or_default();
    }
}

impl App {
    pub(super) fn open_search(&mut self) -> Vec<Effect> {
        let target = self.target().cloned();
        #[cfg(feature = "server")]
        let other = {
            // As the server is now
            if let Some(server) = &self.search.server {
                let mut rows = self.hosting.list.all().iter();
                self.search.server = match rows.find(|r| r.name == server.name) {
                    Some(row) => ServerTarget::of(row),
                    None => None,
                };
            }
            let other = self.search.of_server != self.search.server;
            // Instances have no plugins: back to what they take
            if other && self.search.server.is_none() && self.search.filters.kind == "plugin" {
                self.search.set_kind("mod");
            }
            self.search.of_server.clone_from(&self.search.server);
            // Servers take only from Modrinth
            if self.search.server.is_some() && self.search.filters.site != Site::Modrinth {
                self.search.change_site(Site::Modrinth);
            }
            other
        };
        #[cfg(not(feature = "server"))]
        let other = false;
        if self.search.of != target || other {
            self.search.of.clone_from(&target);
            self.search.chosen = false;
            self.search.stale();
            self.requests.search = self.next();
        }
        self.search.follow(target.as_ref());
        self.search.editing = self.search.results.is_empty();
        if self.search.asked || self.offline {
            return Vec::new();
        }
        // Something to look at while the query is typed
        self.request_search()
    }

    fn request_search(&mut self) -> Vec<Effect> {
        let target = self.target().cloned();
        self.search.follow(target.as_ref());
        self.search.filters.query = self.search.query.text().trim().to_string();
        self.search.results.loading = true;
        self.search.asked = true;
        self.requests.search = self.next();
        vec![Effect::Search(
            self.requests.search,
            self.search.filters.clone(),
        )]
    }

    pub(super) fn run_search(&mut self) -> Vec<Effect> {
        self.search.editing = false;
        if self.offline {
            self.error("offline mode is on (--offline or Settings)");
            return Vec::new();
        }
        let site = self.search.filters.site.title();
        self.info(format!("searching {site} (Esc cancels)"));
        self.request_search()
    }

    fn turn_page(&mut self, by: i32) -> Vec<Effect> {
        let page = self.search.filters.page.saturating_add_signed(by);
        if page == 0 || page > self.search.pages() {
            return Vec::new();
        }
        self.search.filters.page = page;
        self.search.results.restart();
        self.run_search()
    }

    fn open_filters(&mut self) {
        let Some(mut form) = Form::of(self.search.filters.site.search_command()) else {
            return;
        };
        let f = &self.search.filters;
        let limit = f.limit.to_string();
        let page = f.page.to_string();
        for (id, value) in [
            ("query", self.search.query.text()),
            ("type", &f.kind),
            ("project_type", &f.kind),
            ("game_version", &f.game_version),
            ("category", &f.category),
            ("client_side", &f.client_side),
            ("server_side", &f.server_side),
            ("index", &f.index),
            ("limit", &limit),
            ("page", &page),
        ] {
            if !value.is_empty() {
                form.set(id, value);
            }
        }
        if !f.loader.is_empty() {
            form.set_loaders(&f.loader);
        }
        if f.site == Site::CurseForge {
            form.set_words("game_version", &f.game_version);
            form.set_words("category", &f.category);
        }
        self.overlay = Overlay::Filters(Box::new(form));
    }

    /// Takes the filters of the form.
    pub(super) fn apply_filters(&mut self, form: &Form) -> Vec<Effect> {
        let site = self.search.filters.site;
        let read = |ids: &[&str]| ids.iter().find_map(|id| form.value(id)).unwrap_or_default();
        // Only CurseForge is asked for several versions and categories
        let several = |id: &str| match site {
            Site::Modrinth => read(&[id]),
            Site::CurseForge => form.values_of(id).join(" "),
        };
        self.search.query = read(&["query"]).into();
        self.search.filters = SearchRequest {
            site,
            query: String::new(),
            kind: Some(read(&["type", "project_type"]))
                .filter(|k| !k.is_empty())
                .unwrap_or_else(|| "any".into()),
            game_version: several("game_version"),
            loader: form.values_of("loader").join(" "),
            category: several("category"),
            client_side: read(&["client_side"]),
            server_side: read(&["server_side"]),
            index: read(&["index"]),
            page: read(&["page"]).parse().unwrap_or(1),
            limit: read(&["limit"]).parse().unwrap_or(50),
        };
        self.search.chosen = true;
        self.run_search()
    }

    /// Drops every filter; with none left, those that fit the selection come back.
    /// The query is not a filter and stays.
    fn reset_filters(&mut self) -> Vec<Effect> {
        let none = SearchRequest {
            site: self.search.filters.site,
            query: self.search.filters.query.clone(),
            kind: "any".into(),
            page: self.search.filters.page,
            limit: self.search.filters.limit,
            ..SearchRequest::default()
        };
        self.search.chosen = self.search.filters != none;
        self.search.filters = if self.search.chosen {
            none
        } else {
            SearchRequest {
                site: none.site,
                ..SearchRequest::default()
            }
        };
        self.search.stale();
        let effects = self.run_search();
        if !effects.is_empty() {
            self.info(if self.search.chosen {
                "all filters dropped; x again fits the search to the selection"
            } else {
                "the search fits the selection again"
            });
        }
        effects
    }

    fn turn_site(&mut self) -> Vec<Effect> {
        #[cfg(feature = "server")]
        if self.search.server.is_some() {
            self.info("servers get their mods and plugins from Modrinth");
            return Vec::new();
        }
        self.search.change_site(self.search.filters.site.other());
        let target = self.target().cloned();
        self.search.follow(target.as_ref());
        self.run_search()
    }

    pub(super) fn show_project(&mut self, hit: &Hit) -> Vec<Effect> {
        let (site, id) = (hit.site, hit.id.clone());
        self.fetch("fetching details", |n| match site {
            Site::Modrinth => Effect::Project(n, id),
            Site::CurseForge => Effect::CurseforgeProject(n, id),
        })
    }

    fn modrinth_menu(&mut self) {
        let form = |path| Act::Form(path, Vec::new());
        let mut items = Vec::new();
        if let Some(name) = self.instance() {
            let into = Act::Form("modrinth install", vec![("instance", name)]);
            items.push(("Install into the instance, with a plan", into));
        }
        items.extend([
            ("Install with options", form("modrinth install")),
            ("Versions of this project", form("modrinth versions")),
            ("Dependencies of this project", form("modrinth deps")),
            ("Team of this project", form("modrinth members")),
            ("Install one version", form("modrinth install-version")),
            ("Install a datapack", form("modrinth install-datapack")),
            (
                "Install a .mrpack file into a directory",
                form("modrinth install-mrpack"),
            ),
            ("Install by file hash", form("modrinth install-hash")),
            ("Projects of a user", form("modrinth user-projects")),
            ("Categories, loaders, versions", form("modrinth tags")),
        ]);
        self.open_menu("Modrinth", items);
    }

    /// Asks for the versions that fit the target, to choose one.
    pub(super) fn install(&mut self, hit: &Hit) -> Vec<Effect> {
        if self.offline {
            self.error("offline mode is on (--offline or Settings)");
            return Vec::new();
        }
        #[cfg(feature = "server")]
        if let Some(server) = &self.search.server {
            if hit.kind != "mod" && hit.kind != "plugin" {
                let text = format!("the server {} takes only {}s", server.name, server.kind());
                self.error(text);
                return Vec::new();
            }
            let (game, loader) = (server.version.clone(), server.loaders());
            let hit = Box::new(hit.clone());
            return self.fetch("looking for versions", |n| {
                Effect::Releases(n, hit, game, loader)
            });
        }
        let (mut game, mut loader) = (String::new(), String::new());
        if hit.kind == "modpack" {
            game.clone_from(&self.search.filters.game_version);
        } else {
            let Some(target) = self.target() else {
                self.error("nothing to install into: make an instance first (1, n)");
                return Vec::new();
            };
            game.push_str(target.version.as_deref().unwrap_or_default());
            if hit.kind == "mod" {
                loader.push_str(target.loader.unwrap_or_default());
            }
        }
        if hit.kind == "datapack" {
            // It belongs to a world, which the form asks for
            if hit.site == Site::CurseForge {
                return self.open_form("curseforge install", &[("targets", &hit.id)]);
            }
            return self.open_form("modrinth install-datapack", &[("id_or_slug", &hit.id)]);
        }
        let hit = Box::new(hit.clone());
        self.fetch("looking for versions", |n| {
            Effect::Releases(n, hit, game, loader)
        })
    }

    /// Shows what a version needs, or the newest one for the target.
    pub(super) fn dependencies(&mut self, hit: &Hit, version: Option<String>) -> Vec<Effect> {
        if self.offline {
            self.error("offline mode is on (--offline or Settings)");
            return Vec::new();
        }
        let target = self.target().cloned().unwrap_or_default();
        let loader = target.loader.filter(|_| hit.kind == "mod");
        #[allow(unused_mut)]
        let mut request = Box::new(DependencyRequest {
            project: hit.clone(),
            version,
            game: target.version.unwrap_or_default(),
            loader: loader.unwrap_or_default().into(),
            dir: target.dir,
        });
        #[cfg(feature = "server")]
        if let Some(server) = &self.search.server {
            request.game.clone_from(&server.version);
            request.loader = server.loaders();
            request.dir.clone_from(&server.dir);
        }
        self.fetch("looking for dependencies", |n| {
            Effect::Dependencies(n, request)
        })
    }

    /// Installs the newest releases of several projects.
    pub(super) fn install_several(&mut self, site: Site, ids: Vec<String>) -> Vec<Effect> {
        #[cfg(feature = "server")]
        if let Some(server) = &self.search.server {
            let name = server.name.clone();
            return self.fetch("planning the installation", |n| {
                Effect::Host(HostEffect::PlanInstalls(n, name, ids))
            });
        }
        if site == Site::CurseForge {
            return self.install_several_files(&ids);
        }
        let Some(target) = self.target().cloned() else {
            self.error("nothing to install into: make an instance first (1, n)");
            return Vec::new();
        };
        if target.kind == TargetKind::Instance && target.loader.is_some() {
            return self.fetch("planning the installation", |n| {
                Effect::PlanInstalls(n, target.name, ids)
            });
        }
        // The form asks for what is not known
        let mut form_of = vec![("deps", "true")];
        let all = ids.join(" ");
        form_of.push(("targets", &all));
        form_of.extend(target.version.as_deref().map(|v| ("minecraft_version", v)));
        self.open_form("modrinth install", &form_of)
    }

    /// Installs a version the way its type and the target allow.
    pub(super) fn install_release(&mut self, hit: &Hit, release: &ReleaseRow) -> Vec<Effect> {
        if hit.site == Site::CurseForge {
            return self.install_file(hit, release);
        }
        let (id, number) = (release.id.clone(), &release.number);
        if hit.kind == "modpack" {
            let lines = vec![format!(
                "Install '{}' {number} as a new instance?",
                hit.title
            )];
            self.confirm("Install modpack", lines, Effect::InstallPack(id));
            return Vec::new();
        }
        #[cfg(feature = "server")]
        if let Some(server) = &self.search.server {
            let (name, project) = (server.name.clone(), hit.id.clone());
            return self.fetch("planning the installation", |n| {
                Effect::Host(HostEffect::PlanInstall(n, name, project, id))
            });
        }
        let Some(target) = self.target().cloned() else {
            return Vec::new();
        };
        if hit.kind == "mod" && target.kind == TargetKind::Instance {
            let (name, project) = (target.name, hit.id.clone());
            return self.fetch("planning the installation", |n| {
                Effect::PlanInstall(n, name, project, id)
            });
        }
        let needs_loader = hit.kind == "mod";
        let known = target.version.is_some() && (!needs_loader || target.loader.is_some());
        let simple = matches!(hit.kind.as_str(), "mod" | "resourcepack" | "shader");
        let (Some(version), true, Some(dir)) =
            (&target.version, known && simple, target.dir.to_str())
        else {
            return self.open_form("modrinth install-version", &[("version_id", &id)]);
        };
        let mut args = vec![
            "modrinth".to_string(),
            "install-version".into(),
            format!("--game-path={dir}"),
            format!("--game-version={version}"),
            "--deps".into(),
        ];
        if let (true, Some(loader)) = (needs_loader, target.loader) {
            args.push(format!("--loader={loader}"));
        }
        args.push("--".into());
        args.push(id);
        let lines = vec![format!(
            "Install '{}' {number} into {}?",
            hit.title, target.name
        )];
        self.confirm("Install", lines, Effect::Exec(Invocation::new(args)));
        Vec::new()
    }

    pub(super) fn modrinth_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        if self.search.editing {
            match key.code {
                KeyCode::Esc => self.search.editing = false,
                KeyCode::Enter => {
                    self.search.filters.page = 1;
                    return self.run_search();
                }
                KeyCode::Down if !self.search.results.is_empty() => self.search.editing = false,
                // The key that starts editing, pressed out of habit
                KeyCode::Char('/') if self.search.query.is_empty() => {}
                _ => {
                    self.search.query.key(key);
                }
            }
            return Vec::new();
        }
        if key.code == KeyCode::Char('/') {
            self.search.editing = true;
            return Vec::new();
        }
        let page = self.rows();
        if self.search.results.key(key, page) {
            return Vec::new();
        }
        let turn = |all: &[&str], now: &str, back: bool| {
            let at = all.iter().position(|k| *k == now).unwrap_or(0);
            let step = if back { all.len() - 1 } else { 1 };
            all[(at + step) % all.len()].to_string()
        };
        match key.code {
            KeyCode::Char(c @ ('t' | 'T')) => {
                let kind = turn(KINDS, &self.search.filters.kind, c == 'T');
                self.search.set_kind(&kind);
                self.run_search()
            }
            KeyCode::Char('s') => {
                let sorts = self.search.filters.site.sorts();
                self.search.filters.index = turn(sorts, &self.search.filters.index, false);
                self.search.filters.page = 1;
                self.run_search()
            }
            KeyCode::Char('f') => {
                self.open_filters();
                Vec::new()
            }
            KeyCode::Char('x') => self.reset_filters(),
            KeyCode::Char('c') => self.turn_site(),
            KeyCode::Char('m') => {
                match self.search.filters.site {
                    Site::Modrinth => self.modrinth_menu(),
                    Site::CurseForge => self.curseforge_menu(),
                }
                Vec::new()
            }
            KeyCode::Char('n' | ']') | KeyCode::Right => self.turn_page(1),
            KeyCode::Char('N' | '[') | KeyCode::Left => self.turn_page(-1),
            KeyCode::Char('R') => self.run_search(),
            KeyCode::Enter => match self.search.results.current().cloned() {
                Some(hit) => self.show_project(&hit),
                None => Vec::new(),
            },
            KeyCode::Char('d') => match self.search.results.current().cloned() {
                Some(hit) => self.dependencies(&hit, None),
                None => Vec::new(),
            },
            KeyCode::Char('i') => match self.search.results.current().cloned() {
                Some(hit) => self.install(&hit),
                None => Vec::new(),
            },
            // Back to where the server was chosen
            #[cfg(feature = "server")]
            KeyCode::Esc if self.search.server.is_some() => {
                self.search.server = None;
                self.show(Screen::Hosting)
            }
            code => self.other_key(code),
        }
    }
}
