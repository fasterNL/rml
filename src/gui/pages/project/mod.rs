//! A project of Modrinth or CurseForge: what it is, its versions and what it needs.

mod curseforge;
mod plan;
mod text;
mod view;

use std::collections::HashSet;
use std::sync::Arc;

use iced::Task;
use rmlib::extra::curseforge::BlockedFile;
use rmlib::extra::modrinth::{self, Project, TeamMember, Version};

use super::curseforge::Browser;
use super::target::{self, Fit, Target};
use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::pick::{self, Ask};
use crate::gui::route::{Destination, Route};
use crate::gui::strings::path as paths;
use crate::gui::strings::{self, catalog as words, curseforge as cf_words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::Element;
use crate::gui::widgets::dialog::Dialog;
use crate::gui::widgets::feedback::Kind;
use crate::shared::curseforge::Site;
use crate::shared::images::Source;
use crate::shared::modrinth::Installed;
use crate::shared::text::{clean, clean_lines, sanitize};
use crate::shared::{Outcome, error};
use curseforge::Origin;
use plan::{Plan, Request};

/// Versions shown at once.
const PART: usize = 40;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    About,
    Versions,
    Dependencies,
}

#[derive(Debug)]
pub struct Data {
    project: Project,
    versions: Arc<Vec<Version>>,
    team: Vec<TeamMember>,
    about: Vec<text::Block>,
    /// Absent for a project of Modrinth.
    origin: Option<Arc<Origin>>,
}

impl Data {
    fn new(project: Project, mut versions: Vec<Version>, team: Vec<TeamMember>) -> Self {
        versions.sort_by(|a, b| b.date_published.cmp(&a.date_published));
        let about = text::blocks(&clean_lines(&project.body));
        Self {
            project,
            versions: Arc::new(versions),
            team,
            about,
            origin: None,
        }
    }

    /// Its page on the site.
    fn page(&self) -> String {
        let project = &self.project;
        match &self.origin {
            Some(origin) => origin.project.links.website_url.clone(),
            None => format!(
                "https://modrinth.com/{}/{}",
                project.project_type, project.slug
            ),
        }
    }

    fn json(&self) -> String {
        let json = match &self.origin {
            Some(origin) => serde_json::to_string_pretty(&origin.project),
            None => serde_json::to_string_pretty(&self.project),
        };
        json.unwrap_or_default()
    }

    /// The type by which it is installed: Modrinth calls data packs and plugins mods.
    fn kind(&self) -> &str {
        if self.origin.is_some() {
            return &self.project.project_type;
        }
        let loaders = &self.project.loaders;
        let plugin = ["paper", "purpur", "spigot", "bukkit", "folia", "sponge"];
        match self.project.project_type.as_str() {
            "mod" if loaders.iter().all(|l| l == "datapack") && !loaders.is_empty() => "datapack",
            "mod" if !loaders.is_empty() && loaders.iter().all(|l| plugin.contains(&&**l)) => {
                "plugin"
            }
            other => other,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Dependency {
    /// `required`, `optional`, `incompatible`, `embedded` or another word of the site.
    kind: String,
    project: Option<String>,
    title: String,
    about: String,
    icon: Option<Source>,
    installed: bool,
}

/// The plan of an install in its dialog.
struct Planned {
    version: Option<String>,
    asked: u64,
    plan: Option<Outcome<Plan>>,
    replace: bool,
    allow: bool,
    world: Option<String>,
    worlds: Vec<String>,
    folder: String,
    /// The downloads were searched too.
    looked: bool,
}

enum Open {
    Targets(String),
    Plan(Box<Planned>),
    Version(String),
    Picture(Source),
}

#[derive(Default)]
struct Filters {
    game: Option<String>,
    loader: Option<String>,
    channel: Option<String>,
    fits: bool,
}

#[derive(Default)]
pub struct ProjectPage {
    site: Site,
    id: String,
    version: Option<String>,
    /// Show the plan as soon as the project and the targets are there.
    install: bool,
    data: Option<Outcome<Arc<Data>>>,
    targets: Option<Vec<Target>>,
    target: Option<Destination>,
    tab: Tab,
    filters: Filters,
    more: usize,
    deps: Option<Outcome<Arc<Vec<Dependency>>>>,
    picked: HashSet<String>,
    installed: HashSet<String>,
    /// The files of the target that the site knows.
    present: Vec<Installed>,
    open: Option<Open>,
    asked: u64,
    asked_deps: u64,
    asked_plan: u64,
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, Outcome<Arc<Data>>),
    Targets(Vec<Target>),
    Deps(u64, Outcome<Arc<Vec<Dependency>>>, Vec<Installed>),
    /// Stop the install that runs, or put away how it ended.
    StopJob(u64),
    DismissJob(u64),
    Reload,
    Tab(Tab),
    Go(Route),
    Link(String),
    Copy(String),
    Choose,
    Find(String),
    Chosen(Destination),
    Game(Option<String>),
    Loader(Option<String>),
    Channel(Option<String>),
    Fits(bool),
    More,
    Version(String),
    Picture(Source),
    Pick(String, bool),
    PickAll,
    Install(Option<String>),
    Planned(u64, Outcome<Plan>),
    World(String),
    Folder(String),
    BrowseFolder,
    PickedFolder(crate::gui::pick::Picked),
    Replan,
    LookForFiles,
    Replace(bool),
    Allow(bool),
    Apply,
    Close,
}

fn in_browser(act: Browser) -> Message {
    match act {
        Browser::Open(page) => Message::Link(page),
        Browser::Copy(page) => Message::Copy(page),
    }
}

async fn load(site: Site, id: String) -> Outcome<Arc<Data>> {
    if site == Site::CurseForge {
        return curseforge::load(&id).await;
    }
    let project = modrinth::project::get_project(&id).await.map_err(error)?;
    let filters = Default::default();
    let (versions, team) = tokio::join!(
        modrinth::version::get_project_versions(&project.id, &filters),
        modrinth::user::get_team_members(&project.team),
    );
    // The page is whole without the team
    let data = Data::new(project, versions.map_err(error)?, team.unwrap_or_default());
    Ok(Arc::new(data))
}

async fn dependencies(site: Site, chosen: Version, dir: Option<std::path::PathBuf>) -> Deps {
    let present = match dir {
        Some(dir) => target::installed(site, dir).await,
        None => Vec::new(),
    };
    if site == Site::CurseForge {
        let there: Vec<String> = present.iter().map(|p| p.project.clone()).collect();
        let found = curseforge::dependencies(&chosen, &there).await;
        return (found.map(|all| Arc::new(in_order(all))), present);
    }
    let found = async {
        let mut named = Vec::new();
        for dependency in chosen.dependencies {
            let project = match (&dependency.project_id, &dependency.version_id) {
                (Some(project), _) => Some(project.clone()),
                (None, Some(id)) => modrinth::version::get_version(id)
                    .await
                    .ok()
                    .map(|v| v.project_id),
                (None, None) => None,
            };
            named.push((project, dependency));
        }
        let ids: Vec<String> = named.iter().filter_map(|n| n.0.clone()).collect();
        let projects = if ids.is_empty() {
            Vec::new()
        } else {
            modrinth::project::get_projects(&ids).await.map_err(error)?
        };
        let mut all: Vec<Dependency> = Vec::new();
        for (id, dependency) in named {
            let known = projects.iter().find(|p| Some(&p.id) == id.as_ref());
            let title = match known {
                Some(p) => clean(&p.title),
                None => clean(&dependency.file_name.or(id.clone()).unwrap_or_default()),
            };
            if title.is_empty() || all.iter().any(|d| d.title == title) {
                continue;
            }
            all.push(Dependency {
                installed: id
                    .as_ref()
                    .is_some_and(|id| present.iter().any(|p| p.project == *id)),
                kind: clean(&dependency.dependency_type),
                about: known.map_or_else(
                    || words::not_on_modrinth().into(),
                    |p| clean(&p.description),
                ),
                icon: known
                    .and_then(|p| p.icon_url.clone())
                    .filter(|u| !u.is_empty())
                    .map(Source::Url),
                project: known.map(|p| p.id.clone()),
                title,
            });
        }
        Ok(Arc::new(in_order(all)))
    };
    (found.await, present)
}

fn in_order(mut all: Vec<Dependency>) -> Vec<Dependency> {
    let order = ["required", "optional", "incompatible"];
    all.sort_by_key(|d| order.iter().position(|k| *k == d.kind).unwrap_or(9));
    all
}

type Deps = (Outcome<Arc<Vec<Dependency>>>, Vec<Installed>);

impl ProjectPage {
    fn data(&self) -> Option<&Arc<Data>> {
        self.data.as_ref()?.as_ref().ok()
    }

    fn target(&self) -> Option<&Target> {
        let chosen = self.target.as_ref()?;
        let targets = self.targets.as_ref()?;
        let mut targets = targets.iter().filter(|t| t.to.takes(self.site));
        targets.find(|t| t.to == *chosen)
    }

    fn fit(&self) -> Fit {
        let kind = self.data().map_or("mod", |d| d.kind());
        self.target().map_or_else(Fit::default, |t| t.fit(kind))
    }

    /// The newest file of this project in the target.
    fn here(&self) -> Option<&Installed> {
        let data = self.data()?;
        if matches!(data.kind(), "modpack" | "world") {
            return None;
        }
        let mine = self.present.iter().filter(|p| p.project == data.project.id);
        mine.max_by(|a, b| a.date.cmp(&b.date))
    }

    /// A version that fits the target and is newer than the installed one.
    fn update_to(&self) -> Option<&Version> {
        let have = self.here()?;
        let newest = plan::newest(&self.data()?.versions, &self.fit())?;
        (newest.id != have.version && newest.date_published > have.date).then_some(newest)
    }

    /// The version that is installed if none is chosen.
    fn suggested(&self) -> Option<&Version> {
        let versions = &self.data()?.versions;
        match &self.version {
            Some(id) => versions.iter().find(|v| v.id == *id),
            None => plan::newest(versions, &self.fit()),
        }
    }

    /// Asks what the suggested version needs.
    fn need(&mut self, env: &Env) -> Effect<Message> {
        self.asked_deps += 1;
        self.picked.clear();
        let asked = self.asked_deps;
        let first = || self.data()?.versions.first();
        let Some(chosen) = self.suggested().or_else(first).cloned() else {
            self.deps = self.data().map(|_| Ok(Arc::default()));
            return Effect::none();
        };
        // Tests ask no network
        if env.fixed.is_some() {
            return Effect::none();
        }
        self.deps = None;
        let (site, dir) = (self.site, self.target().map(|t| t.dir.clone()));
        Do::Run(Task::future(async move {
            let (deps, present) = dependencies(site, chosen, dir).await;
            Message::Deps(asked, deps, present)
        }))
        .into()
    }

    /// The project or the targets came.
    fn arrived(&mut self, env: &Env) -> Effect<Message> {
        if self.data().is_none() || self.targets.is_none() {
            return Effect::none();
        }
        let effect = self.need(env);
        if std::mem::take(&mut self.install) {
            let version = self.version.clone();
            return effect.and_all(self.start(version, env));
        }
        effect
    }

    /// Opens the dialog of an install and plans it.
    fn start(&mut self, version: Option<String>, env: &Env) -> Effect<Message> {
        let worlds = self
            .target()
            .map_or_else(Vec::new, |t| plan::worlds(&t.dir));
        let folder = self
            .target()
            .map_or_else(String::new, |t| t.dir.join("saves").display().to_string());
        self.open = Some(Open::Plan(Box::new(Planned {
            version,
            asked: 0,
            plan: None,
            replace: false,
            allow: false,
            world: worlds.first().cloned(),
            worlds,
            folder,
            looked: false,
        })));
        self.replan(env)
    }

    fn replan(&mut self, env: &Env) -> Effect<Message> {
        self.asked_plan += 1;
        let (Some(data), Some(Open::Plan(planned))) = (self.data().cloned(), &self.open) else {
            return Effect::none();
        };
        let request = Request {
            kind: data.kind().to_string(),
            project: data.project.id.clone(),
            title: data.project.title.clone(),
            target: self.target().cloned(),
            versions: data.versions.clone(),
            version: planned.version.clone(),
            extras: self.picked.iter().cloned().collect(),
            world: planned.world.clone(),
            folder: planned.folder.clone(),
            have: self.here().map(|p| p.path.clone()),
            downloads: env.searched(planned.looked),
        };
        let asked = self.asked_plan;
        if let Some(Open::Plan(planned)) = &mut self.open {
            (planned.asked, planned.plan, planned.replace) = (asked, None, false);
        }
        let (instances, origin) = (env.instances(), data.origin.clone());
        Do::Run(Task::future(async move {
            let made = match origin {
                Some(origin) => curseforge::make(instances, request, &origin).await,
                None => plan::make(instances, request).await,
            };
            Message::Planned(asked, made.map_err(|e| clean(&e)))
        }))
        .into()
    }

    /// The plan, if it may be applied as it stands.
    fn ready(&self) -> Option<&Plan> {
        let Some(Open::Plan(planned)) = &self.open else {
            return None;
        };
        let plan = planned.plan.as_ref()?.as_ref().ok()?;
        let fine = match plan {
            Plan::Mods { plan, .. } => {
                !plan.is_empty() && (plan.problems.is_empty() || planned.allow)
            }
            Plan::Files { files, .. } => {
                !files.is_empty() && (planned.replace || files.iter().all(|f| !f.exists))
            }
            Plan::Pack { blocked, .. } => blocked.is_empty(),
        };
        fine.then_some(plan)
    }

    fn apply(&mut self, env: &Env) -> Effect<Message> {
        let (Some(plan), Some(Open::Plan(planned))) = (self.ready().cloned(), &self.open) else {
            return Effect::none();
        };
        let (replace, allow) = (planned.replace, planned.allow);
        let pack = matches!(plan, Plan::Pack { .. });
        let target = self.target().filter(|_| !pack);
        let project = self.data().map(|d| d.project.id.clone());
        let left = plan.blocked().len();
        let own = |file: &BlockedFile| Some(file.project_id.to_string()) == project;
        let without_it = plan.blocked().iter().any(own);
        if target.is_some_and(|t| env.games.is_active(&t.key())) {
            return Effect::toast(Kind::Warning, words::running());
        }
        let title = self
            .data()
            .map_or_else(String::new, |d| sanitize(&d.project.title));
        let into = target.map_or_else(String::new, |t| sanitize(&t.name));
        let (key, instances) = (target.map(Target::key), env.instances());
        self.open = None;
        let name = title.clone();
        let mut job = Job::online(
            words::installing(&title),
            Changed::Library,
            move |progress| async move {
                let work = plan::apply(instances, plan, replace, allow, &progress);
                let made = progress.bytes.track(work).await.map_err(|e| clean(&e))?;
                Ok(match made {
                    Some((instance, 0)) => words::made_instance(&sanitize(&instance)),
                    Some((instance, waits)) => {
                        cf_words::made_unfinished(waits, &sanitize(&instance))
                    }
                    None if without_it => cf_words::installed_rest(&name, &into),
                    None if left > 0 => cf_words::installed_without(left, &name, &into),
                    None => words::installed_into(&name, &into),
                })
            },
        );
        if let Some(key) = key {
            job = job.holds(key);
        }
        if let Some(project) = project {
            job = job.about(project);
        }
        Do::Start(job).into()
    }
}

impl Page for ProjectPage {
    type Message = Message;

    fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
        let Route::Project {
            site,
            id,
            into,
            install,
            version,
        } = route
        else {
            return Effect::none();
        };
        if self.id != *id || self.site != *site {
            *self = Self {
                site: *site,
                id: id.clone(),
                asked: self.asked,
                asked_deps: self.asked_deps,
                asked_plan: self.asked_plan,
                ..Self::default()
            };
        }
        self.open = None;
        (self.install, self.version) = (*install, version.clone());
        if into.is_some() && self.target != *into {
            self.target.clone_from(into);
            self.present.clear();
            self.installed.clear();
        }
        self.targets = None;
        self.asked += 1;
        let (instances, fixed) = (env.instances(), env.fixed.is_some());
        let targets = Do::Run(Task::future(async move {
            Message::Targets(target::load(instances, fixed).await)
        }));
        let mut effect = Effect::from(targets);
        if !fixed {
            let (asked, site, id) = (self.asked, self.site, self.id.clone());
            // CurseForge gives the files of a project in many answers
            let known = self.data().filter(|_| site == Site::CurseForge).cloned();
            effect = effect.and(Do::Run(Task::future(async move {
                if let Some(known) = known {
                    return Message::Loaded(asked, Ok(known));
                }
                Message::Loaded(asked, load(site, id).await.map_err(|e| clean(&e)))
            })));
        }
        effect
    }

    fn changed(&mut self, what: Changed, env: &Env) -> Effect<Message> {
        match what {
            Changed::Library => self.need(env),
            Changed::Servers => Effect::none(),
        }
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Loaded(asked, _) if asked != self.asked => {}
            Message::Loaded(_, Ok(data)) => {
                let project = &data.project;
                let mut pictures: Vec<Source> = Vec::new();
                let icon = project.icon_url.clone().filter(|u| !u.is_empty());
                pictures.extend(icon.map(Source::Url));
                pictures.extend(project.gallery.iter().map(|g| Source::Url(g.url.clone())));
                pictures.extend(data.about.iter().filter_map(|block| match block {
                    text::Block::Picture(url) => Some(Source::Url(url.clone())),
                    _ => None,
                }));
                self.data = Some(Ok(data));
                let effect = Effect(pictures.into_iter().map(Do::Image).collect());
                return effect.and_all(self.arrived(env));
            }
            Message::Loaded(_, Err(e)) => self.data = Some(Err(e)),
            Message::Targets(targets) => {
                self.targets = Some(targets);
                if self.target().is_none() {
                    let mut all = self.targets.iter().flatten();
                    let first = all.find(|t| t.to.takes(self.site));
                    self.target = first.map(|t| t.to.clone());
                }
                return self.arrived(env);
            }
            Message::Deps(asked, ..) if asked != self.asked_deps => {}
            Message::Deps(_, deps, present) => {
                self.installed = present.iter().map(|p| p.project.clone()).collect();
                self.present = present;
                let icons = deps.iter().flat_map(|d| d.iter());
                let icons = icons.filter_map(|d| d.icon.clone());
                let effect = Effect(icons.map(Do::Image).collect());
                self.deps = Some(deps);
                return effect;
            }
            Message::Reload => {
                self.data = None;
                let route = Route::Project {
                    site: self.site,
                    id: self.id.clone(),
                    into: self.target.clone(),
                    install: false,
                    version: self.version.clone(),
                };
                return self.open(&route, env);
            }
            Message::Tab(tab) => self.tab = tab,
            Message::StopJob(id) => return Do::StopTask(id).into(),
            Message::DismissJob(id) => return Do::DismissTask(id).into(),
            Message::Go(route) => return Do::Go(route).into(),
            Message::Link(address) => {
                if let Some(address) = text::web(&address) {
                    return Do::Open(address.into()).into();
                }
            }
            Message::Copy(text) => {
                return Effect::from(Do::Run(iced::clipboard::write(text)))
                    .and_all(Effect::toast(Kind::Info, words::copied()));
            }
            Message::Choose => {
                self.open = Some(Open::Targets(String::new()));
                return target::focus("catalog-target").into();
            }
            Message::Find(text) => self.open = Some(Open::Targets(text)),
            Message::Chosen(to) => {
                (self.target, self.open, self.version) = (Some(to), None, None);
                // What the old target had says nothing about this one
                self.present.clear();
                self.installed.clear();
                return self.need(env);
            }
            Message::Game(game) => (self.filters.game, self.more) = (game, 0),
            Message::Loader(loader) => (self.filters.loader, self.more) = (loader, 0),
            Message::Channel(channel) => (self.filters.channel, self.more) = (channel, 0),
            Message::Fits(fits) => (self.filters.fits, self.more) = (fits, 0),
            Message::More => self.more += PART,
            Message::Version(id) => self.open = Some(Open::Version(id)),
            Message::Picture(source) => self.open = Some(Open::Picture(source)),
            Message::Pick(id, true) => {
                self.picked.insert(id);
            }
            Message::Pick(id, false) => {
                self.picked.remove(&id);
            }
            Message::PickAll => {
                let deps = self.deps.iter().flatten().flat_map(|d| d.iter());
                let optional = deps.filter(|d| d.kind == "optional" && !d.installed);
                self.picked = optional.filter_map(|d| d.project.clone()).collect();
            }
            Message::Install(version) => return self.start(version, env),
            Message::Planned(asked, made) => {
                if let Some(Open::Plan(planned)) = &mut self.open
                    && planned.asked == asked
                {
                    planned.plan = Some(made);
                }
            }
            Message::World(world) => {
                if let Some(Open::Plan(planned)) = &mut self.open {
                    planned.world = Some(world);
                }
                return self.replan(env);
            }
            Message::BrowseFolder => {
                return pick::ask(env, Ask::folder(paths::folder()), Message::PickedFolder);
            }
            Message::PickedFolder(picked) => {
                return pick::then(picked, |path| self.update(Message::Folder(path), env));
            }
            Message::Folder(folder) => {
                if let Some(Open::Plan(planned)) = &mut self.open {
                    planned.folder = folder;
                }
            }
            Message::Replan => return self.replan(env),
            Message::LookForFiles => {
                if let Some(Open::Plan(planned)) = &mut self.open {
                    planned.looked = true;
                }
                return self.replan(env);
            }
            Message::Replace(on) => {
                if let Some(Open::Plan(planned)) = &mut self.open {
                    planned.replace = on;
                }
            }
            Message::Allow(on) => {
                if let Some(Open::Plan(planned)) = &mut self.open {
                    planned.allow = on;
                }
            }
            Message::Apply => return self.apply(env),
            Message::Close => self.open = None,
        }
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        self.top(env)
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        match &self.data {
            Some(Err(e)) if super::curseforge::no_key(e) => {
                super::curseforge::needs_key(&env.ui, in_browser)
            }
            None => crate::gui::widgets::feedback::loading_tiles(&env.ui, 1, 5),
            Some(Err(e)) => {
                let again = crate::gui::widgets::button::text_button(&env.ui, strings::try_again())
                    .on_press(Message::Reload);
                crate::gui::widgets::feedback::failed(
                    &env.ui,
                    match self.site {
                        Site::Modrinth => words::no_answer(),
                        Site::CurseForge => cf_words::no_answer(),
                    },
                    e,
                    vec![again.into()],
                )
            }
            Some(Ok(data)) => self.body(env, data),
        }
    }

    fn dialog<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        self.over(env)
    }
}

#[cfg(test)]
impl ProjectPage {
    /// As if this had been loaded.
    pub fn show(
        &mut self,
        project: Project,
        versions: Vec<Version>,
        targets: Vec<Target>,
        env: &Env,
    ) {
        let data = Arc::new(Data::new(project, versions, Vec::new()));
        let _ = self.update(Message::Targets(targets), env);
        let _ = self.update(Message::Loaded(self.asked, Ok(data)), env);
    }

    pub async fn load_curseforge(&mut self, id: &str, targets: Vec<Target>, env: &Env) {
        let data = curseforge::load(id).await;
        let _ = self.update(Message::Targets(targets), env);
        let _ = self.update(Message::Loaded(self.asked, data), env);
    }

    pub async fn load_needs(&mut self, env: &Env) {
        let chosen = self.suggested().cloned().unwrap();
        let dir = self.target().map(|t| t.dir.clone());
        let (deps, present) = dependencies(self.site, chosen, dir).await;
        let _ = self.update(Message::Deps(self.asked_deps, deps, present), env);
    }

    pub fn description(&self) -> &[text::Block] {
        &self.data().unwrap().about
    }

    pub fn needs(&self) -> Vec<(String, String, bool)> {
        let all = self.deps.iter().flatten().flat_map(|d| d.iter());
        all.map(|d| (d.title.clone(), d.kind.clone(), d.installed))
            .collect()
    }

    pub fn waits_for(&self) -> (Vec<String>, bool) {
        let planned = match &self.open {
            Some(Open::Plan(planned)) => planned.plan.as_ref(),
            _ => None,
        };
        let plan = planned.expect("a plan");
        let names = match plan {
            Ok(plan) => plan.blocked().iter().map(|f| f.file_name.clone()).collect(),
            Err(e) => vec![e.clone()],
        };
        (names, self.ready().is_some())
    }

    /// As if these files of the target were known.
    pub fn have(&mut self, present: Vec<Installed>, env: &Env) {
        let asked = self.asked_deps;
        let _ = self.update(Message::Deps(asked, Ok(Arc::default()), present), env);
    }

    /// The installed version, and what would update it.
    pub fn offer(&self) -> (Option<&str>, Option<&str>) {
        let have = self.here().map(|p| p.number.as_str());
        (have, self.update_to().map(|v| v.id.as_str()))
    }

    /// The dialog of an install with this plan of files; whether it may be applied.
    pub fn planned(&mut self, exists: bool, replace: bool) -> bool {
        let file = plan::PlanFile {
            version: "v".into(),
            name: "one.zip".into(),
            exists,
        };
        self.open = Some(Open::Plan(Box::new(Planned {
            version: None,
            asked: 0,
            plan: Some(Ok(Plan::Files {
                files: vec![file],
                dir: "/nowhere".into(),
                server: None,
                skipped: Vec::new(),
                old: None,
                blocked: Vec::new(),
                chosen: None,
            })),
            replace,
            allow: false,
            world: None,
            worlds: Vec::new(),
            folder: String::new(),
            looked: false,
        })));
        self.ready().is_some()
    }
}
