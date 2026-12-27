//! Searching Modrinth, and CurseForge in the same way.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iced::keyboard::Key;
use iced::widget::{Id, column, container, row, space};
use iced::{Center, Fill, Task};
use rmlib::extra::curseforge::{self as cf, MAX_RESULTS};
use rmlib::extra::modrinth::{
    ProjectType, SearchHit, SearchIndex, SearchOptions, SideSupport, search, tag,
};

use super::curseforge::{self, Browser};
use super::target::{self, Fit, Target};
use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::games::Spec;
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::route::{Destination, Route};
use crate::gui::strings::{self, catalog as words, curseforge as cf_words};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::{icon_button, surface, text_button};
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::data::{badge, list};
use crate::gui::widgets::dialog::Dialog;
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::input::{self, check, segments, select};
use crate::gui::widgets::{Element, picture, slot};
use crate::shared::command::{Invocation, run};
use crate::shared::curseforge::{Site, class, key, sort};
use crate::shared::images::Source;
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error};

const FIND: &str = "modrinth-find";
const BY_NAME: &str = "modrinth-by-name";
/// Typing waits this long before it asks.
const PAUSE: Duration = Duration::from_millis(350);
const LIMITS: [u32; 3] = [10, 20, 50];

/// The types of projects, in the order of [`words::types()`].
const TYPES: [Option<ProjectType>; 8] = [
    None,
    Some(ProjectType::Mod),
    Some(ProjectType::Modpack),
    Some(ProjectType::Resourcepack),
    Some(ProjectType::Shader),
    Some(ProjectType::Datapack),
    Some(ProjectType::Plugin),
    Some(ProjectType::World),
];

/// One of a list, by its place in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice(usize, String);

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

fn choices<'a>(words: impl IntoIterator<Item = &'a str>) -> Vec<Choice> {
    let words = words.into_iter().enumerate();
    words.map(|(n, w)| Choice(n, w.to_string())).collect()
}

#[derive(Clone, Debug)]
pub struct Found {
    hits: Vec<SearchHit>,
    total: u64,
    projects: Vec<cf::Project>,
}

#[derive(Clone, Debug, Default)]
pub struct Tags {
    games: Vec<String>,
    categories: Vec<Category>,
}

#[derive(Clone, Debug)]
pub struct Category {
    kind: String,
    id: String,
    name: String,
}

#[derive(Default)]
pub struct Modrinth {
    /// The last search that was opened from another page.
    route: Option<Route>,
    site: Site,
    kind: usize,
    query: String,
    sort: usize,
    games: Vec<String>,
    loaders: Vec<String>,
    categories: Vec<String>,
    /// Client and server side, as places in [`words::sides()`].
    sides: [usize; 2],
    limit: usize,
    page: u32,
    targets: Vec<Target>,
    target: Option<Destination>,
    /// The targets were read at least once.
    known: bool,
    tags: Tags,
    cf_categories: Vec<Category>,
    /// How often a search was asked for or put off: only the last one counts.
    asked: u64,
    found: Option<Outcome<Arc<Found>>>,
    /// The projects that are in the folder of `marked` already.
    installed: HashSet<String>,
    marked: Option<PathBuf>,
    searching: bool,
    /// What is typed to find a target, while that is open.
    choosing: Option<String>,
    by_name: Option<String>,
    looking: bool,
    /// The filters are to be fitted once the targets are read again.
    refit: bool,
}

#[derive(Clone, Debug)]
pub enum Message {
    Targets(Vec<Target>),
    Tags(Outcome<Tags>),
    Categories(Vec<Category>),
    Site(Site),
    Browser(Browser),
    Typed(String),
    /// The pause after typing is over.
    Due(u64),
    Found(u64, Outcome<Arc<Found>>),
    Installed(u64, HashSet<String>),
    Again,
    Type(usize),
    Sort(Choice),
    AddGame(Choice),
    DropGame(String),
    Loader(String, bool),
    Category(String, bool),
    Side(usize, usize),
    Limit(usize),
    Page(u32),
    Fit,
    Drop,
    Choose,
    Find(String),
    Chosen(Destination),
    CloseChoose,
    Go(Route),
    Open(String, bool),
    Copy(bool),
    ByName,
    Name(String),
    Look(bool),
    Looked(bool, Outcome<(String, Option<String>)>),
    Close,
}

/// Only servers take plugins.
fn has(site: Site, kind: usize) -> bool {
    site == Site::Modrinth || TYPES[kind] != Some(ProjectType::Plugin)
}

fn loaders_of(site: Site, kind: usize) -> &'static [&'static str] {
    match TYPES[kind] {
        None | Some(ProjectType::Mod | ProjectType::Modpack) if site == Site::CurseForge => {
            &["fabric", "quilt", "neoforge", "forge"]
        }
        _ if site == Site::CurseForge => &[],
        Some(ProjectType::Mod | ProjectType::Modpack) => &["fabric", "quilt", "neoforge", "forge"],
        Some(ProjectType::Plugin) => &["paper", "purpur", "spigot", "bukkit", "folia"],
        Some(ProjectType::Shader) => &["iris", "optifine"],
        None => &["fabric", "quilt", "neoforge", "forge", "paper"],
        _ => &[],
    }
}

impl Modrinth {
    pub fn site(&self) -> Site {
        self.site
    }

    /// Goes to this site before the page is opened.
    pub fn turn_to(&mut self, site: Site) {
        if self.site != site {
            self.asked += 1;
            self.go_to(site);
        }
    }

    /// The chosen one, or the first if the site has nothing for it.
    fn target(&self) -> Option<&Target> {
        let mut targets = self.targets.iter().filter(|t| t.to.takes(self.site));
        match &self.target {
            Some(chosen) if chosen.takes(self.site) => targets.find(|t| t.to == *chosen),
            _ => targets.next(),
        }
    }

    /// [`Self::target`], also before the targets are read.
    fn destination(&self) -> Option<Destination> {
        let known = self.target().map(|t| &t.to).or(self.target.as_ref());
        known.filter(|to| to.takes(self.site)).cloned()
    }

    fn kind(&self) -> usize {
        if has(self.site, self.kind) {
            self.kind
        } else {
            1
        }
    }

    /// Filters that let through what the target takes.
    fn fit(&mut self) {
        let kind = TYPES[self.kind()].map_or("mod", |k| k.as_str());
        let fit = self.target().map_or_else(Fit::default, |t| t.fit(kind));
        self.games = fit.game.into_iter().collect();
        self.loaders = if TYPES[self.kind()].is_none() {
            Vec::new()
        } else {
            fit.loaders
        };
        self.page = 0;
    }

    fn options(&self) -> SearchOptions {
        let side = |n: usize| match n {
            1 => Some(SideSupport::Required),
            2 => Some(SideSupport::Optional),
            _ => None,
        };
        let limit = LIMITS[self.limit];
        SearchOptions {
            query: Some(self.query.trim().to_string()),
            project_type: TYPES[self.kind()],
            game_versions: self.games.clone(),
            loaders: self.loaders.clone(),
            categories: self.categories.clone(),
            client_side: side(self.sides[0]),
            server_side: side(self.sides[1]),
            index: Some(match self.sort {
                1 => SearchIndex::Downloads,
                2 => SearchIndex::Follows,
                3 => SearchIndex::Newest,
                4 => SearchIndex::Updated,
                _ => SearchIndex::Relevance,
            }),
            page: None,
            limit: Some(limit),
            offset: Some(self.page.saturating_mul(limit)),
        }
    }

    /// CurseForge filters by loader only together with a version.
    fn known_loaders(&self) -> Vec<String> {
        if self.games.is_empty() {
            return Vec::new();
        }
        let known = loaders_of(self.site, self.kind());
        let loaders = self.loaders.iter().filter(|l| known.contains(&l.as_str()));
        loaders.cloned().collect()
    }

    /// `options` for CurseForge, which has no sides.
    fn curseforge_options(&self) -> cf::SearchOptions {
        let mut options = cf::SearchOptions::default();
        options.query = Some(self.query.trim().to_string());
        options.class = TYPES[self.kind()].and_then(|kind| class(kind.as_str()));
        options.game_versions.clone_from(&self.games);
        options.loaders = self.known_loaders();
        let categories = self.categories.iter().filter_map(|id| id.parse().ok());
        options.categories = categories.collect();
        options.sort = sort(self.site.sorts()[self.sort]);
        options.page = Some(self.page + 1);
        options.limit = Some(LIMITS[self.limit]);
        options
    }

    fn go_to(&mut self, site: Site) {
        let sort = self.site.sorts()[self.sort];
        let before = (self.kind(), self.destination());
        self.site = site;
        self.sort = site.sorts().iter().position(|s| *s == sort).unwrap_or(0);
        (self.found, self.page, self.marked) = (None, 0, None);
        self.categories.clear();
        if (self.kind(), self.destination()) != before {
            self.fit();
        }
    }

    fn load_categories(&self, env: &Env) -> Effect<Message> {
        if self.site != Site::CurseForge || !self.cf_categories.is_empty() || env.fixed.is_some() {
            return Effect::none();
        }
        Do::Run(Task::future(async {
            let all = curseforge::categories().await.unwrap_or_default();
            let all = all.into_iter();
            let all = all.map(|(kind, id, name)| Category { kind, id, name });
            Message::Categories(all.collect())
        }))
        .into()
    }

    /// Asks now; the answer to what was asked before is dropped.
    fn search(&mut self) -> Effect<Message> {
        self.asked += 1;
        self.searching = true;
        let (asked, options) = (self.asked, self.options());
        let (site, dir) = (self.site, self.target().map(|t| t.dir.clone()));
        let ask = match site {
            Site::Modrinth => Do::Run(Task::future(async move {
                let found = search(&options).await.map_err(error);
                let found = found.map(|found| {
                    Arc::new(Found {
                        hits: found.hits,
                        total: found.total_hits,
                        projects: Vec::new(),
                    })
                });
                Message::Found(asked, found)
            })),
            Site::CurseForge => {
                let options = self.curseforge_options();
                Do::Run(Task::future(async move {
                    let found = curseforge::search(&options).await;
                    Message::Found(asked, found.map(|(all, total)| Found::of(all, total)))
                }))
            }
        };
        if self.marked != dir {
            self.installed.clear();
            self.marked.clone_from(&dir);
        }
        let Some(dir) = dir else {
            return ask.into();
        };
        // The marks do not hold up the list
        let marks = Do::Run(Task::future(async move {
            let found = target::installed(site, dir).await;
            let projects = found.into_iter().map(|one| one.project).collect();
            Message::Installed(asked, projects)
        }));
        Effect::from(ask).and(marks)
    }

    fn anew(&mut self) -> Effect<Message> {
        self.page = 0;
        self.search()
    }

    fn command(&self) -> String {
        let mut text = format!("rml {}", self.site.search_command());
        let quote = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
        if !self.query.trim().is_empty() {
            text = format!("{text} {}", quote(self.query.trim()));
        }
        if let Some(kind) = TYPES[self.kind()] {
            text = format!("{text} --type {}", kind.as_str());
        }
        let loaders = match self.site {
            Site::Modrinth => self.loaders.clone(),
            Site::CurseForge => self.known_loaders(),
        };
        for (flag, values) in [
            ("--game-version", &self.games),
            ("--loader", &loaders),
            ("--category", &self.categories),
        ] {
            for value in values {
                text = format!("{text} {flag} {}", quote(value));
            }
        }
        format!("{text} --limit {}", LIMITS[self.limit])
    }

    /// Installs all of `names` as `rml modrinth install` does.
    fn several(&mut self, names: Vec<String>, env: &Env) -> Effect<Message> {
        let warn = |text| Effect::toast(Kind::Warning, text);
        let target = self.destination();
        let (into, option, changes) = match &target {
            Some(Destination::Instance(name)) => (name, "instance", Changed::Library),
            Some(Destination::Server(name)) => (name, "server", Changed::Servers),
            _ if self.site == Site::CurseForge => return warn(cf_words::several_where()),
            _ => return warn(words::several_where()),
        };
        let key = Spec::instance_key(into);
        if option == "instance" && env.games.is_active(&key) {
            return warn(strings::instance::running());
        }
        let site = match self.site {
            Site::Modrinth => "modrinth",
            Site::CurseForge => "curseforge",
        };
        let mut args = vec![site.to_string(), "install".into()];
        args.extend([format!("--{option}={into}"), "--yes".into(), "--".into()]);
        let count = names.len();
        args.extend(names);
        let (invocation, into) = (Invocation::new(args), sanitize(into));
        let title = words::installing_several(count, &into);
        // Not to be stopped: it may be in the middle of changing files
        let mut job = Job::online(title, changes, move |progress| async move {
            progress.whole(true);
            let (_stop, stopped) = tokio::sync::watch::channel(false);
            let told = progress.clone();
            let show = move |lines: Vec<String>| {
                if let Some(line) = lines.last() {
                    told.stage(clean(line));
                }
            };
            run(&invocation, stopped, show).await?;
            Ok(words::installed_several(count, &into))
        });
        if option == "instance" {
            job = job.holds(key);
        }
        self.by_name = None;
        Do::Start(job).into()
    }

    fn look(&mut self, install: bool, env: &Env) -> Effect<Message> {
        let text = self.by_name.clone().unwrap_or_default().trim().to_string();
        let names: Vec<String> = text.split_whitespace().map(str::to_string).collect();
        if names.len() > 1 {
            return if install {
                self.several(names, env)
            } else {
                Effect::toast(Kind::Warning, words::several_show())
            };
        }
        if text.is_empty() || self.looking {
            return Effect::none();
        }
        self.looking = true;
        let site = self.site;
        Do::Run(Task::future(async move {
            Message::Looked(install, resolve(site, &text).await)
        }))
        .into()
    }
}

/// The project, and the version if the text names one.
async fn resolve(site: Site, text: &str) -> Outcome<(String, Option<String>)> {
    use rmlib::extra::modrinth::{project, version};
    if site == Site::CurseForge {
        let found = key::client()?.find_project(text, None).await;
        return Ok((found.map_err(error)?.id.to_string(), None));
    }
    let hash = matches!(text.len(), 40 | 128) && text.chars().all(|c| c.is_ascii_hexdigit());
    if hash {
        let found = version::get_version_by_hash(text).await.map_err(error)?;
        return Ok((found.project_id, Some(found.id)));
    }
    match project::get_project(text).await {
        Ok(project) => Ok((project.id, None)),
        Err(e) => match version::get_version(text).await {
            Ok(found) => Ok((found.project_id, Some(found.id))),
            Err(_) => Err(error(e)),
        },
    }
}

impl Page for Modrinth {
    type Message = Message;

    fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
        (self.choosing, self.by_name, self.looking) = (None, None, false);
        if let Route::Find { site, into, kind } = route {
            // Back from a project the site that was chosen here stays
            if self.route.replace(route.clone()).as_ref() != Some(route) {
                self.go_to(*site);
            }
            self.kind = TYPES.iter().position(|t| *t == Some(*kind)).unwrap_or(0);
            if into.is_some() {
                self.target.clone_from(into);
            }
            self.query.clear();
            self.categories.clear();
            self.sides = [0; 2];
            (self.found, self.known, self.refit) = (None, true, true);
            // With what was read before; again when the targets are there
            self.fit();
        }
        let (instances, fixed) = (env.instances(), env.fixed.is_some());
        let targets =
            Task::future(async move { Message::Targets(target::load(instances, fixed).await) });
        let mut effect = Effect::from(Do::Run(targets));
        if self.tags.games.is_empty() && !fixed {
            effect = effect.and(Do::Run(Task::future(async {
                let read = async {
                    let (games, categories) =
                        tokio::try_join!(tag::get_game_versions(), tag::get_categories())
                            .map_err(error)?;
                    let games = games.into_iter().filter(|g| g.version_type == "release");
                    Ok(Tags {
                        games: games.map(|g| sanitize(&g.version)).collect(),
                        categories: categories
                            .into_iter()
                            .map(|c| Category {
                                kind: c.project_type,
                                id: c.name.clone(),
                                name: c.name,
                            })
                            .collect(),
                    })
                };
                Message::Tags(read.await)
            })));
        }
        effect.and_all(self.load_categories(env))
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Targets(targets) => {
                let had = self.target().is_some();
                self.targets = targets;
                let first = !std::mem::replace(&mut self.known, true);
                if !self
                    .targets
                    .iter()
                    .any(|t| Some(&t.to) == self.target.as_ref())
                {
                    self.target = self.targets.first().map(|t| t.to.clone());
                }
                if first && self.kind == 0 {
                    self.kind = 1;
                }
                if std::mem::take(&mut self.refit) || !had && self.target().is_some() {
                    self.fit();
                }
                // Tests ask no network
                if env.fixed.is_none() {
                    return self.search();
                }
            }
            Message::Tags(Ok(tags)) => self.tags = tags,
            Message::Tags(Err(_)) => {}
            Message::Categories(all) => self.cf_categories = all,
            Message::Site(site) => {
                self.asked += 1;
                self.go_to(site);
                // Tests ask no network
                if env.fixed.is_none() {
                    return self.load_categories(env).and_all(self.search());
                }
            }
            Message::Browser(act) => return act.effect(),
            Message::Typed(text) => {
                self.query = text;
                self.asked += 1;
                let asked = self.asked;
                return Do::Run(Task::future(async move {
                    tokio::time::sleep(PAUSE).await;
                    Message::Due(asked)
                }))
                .into();
            }
            Message::Due(asked) if asked == self.asked => return self.anew(),
            Message::Due(_) => {}
            Message::Found(asked, _) | Message::Installed(asked, _) if asked != self.asked => {}
            Message::Installed(_, projects) => self.installed = projects,
            Message::Found(_, found) => {
                self.searching = false;
                let icons = found.iter().flat_map(|f| &f.hits).filter_map(icon_of);
                let effect = Effect(icons.map(Do::Image).collect());
                self.found = Some(found.map_err(|e| clean(&e)));
                return effect;
            }
            Message::Again => return self.search(),
            Message::Type(kind) => {
                self.kind = kind;
                self.categories.clear();
                self.fit();
                return self.anew();
            }
            Message::Sort(sort) => {
                self.sort = sort.0;
                return self.anew();
            }
            Message::AddGame(game) => {
                if !self.games.contains(&game.1) {
                    self.games.push(game.1);
                }
                return self.anew();
            }
            Message::DropGame(game) => {
                self.games.retain(|g| *g != game);
                return self.anew();
            }
            Message::Loader(name, on) => {
                self.loaders.retain(|l| *l != name);
                if on {
                    self.loaders.push(name);
                }
                return self.anew();
            }
            Message::Category(name, on) => {
                self.categories.retain(|c| *c != name);
                if on {
                    self.categories.push(name);
                }
                return self.anew();
            }
            Message::Side(which, value) => {
                self.sides[which] = value;
                return self.anew();
            }
            Message::Limit(limit) => {
                self.limit = limit;
                return self.anew();
            }
            Message::Page(page) => {
                self.page = page;
                return self.search();
            }
            Message::Fit => {
                self.fit();
                return self.search();
            }
            Message::Drop => {
                self.games.clear();
                self.loaders.clear();
                self.categories.clear();
                self.sides = [0; 2];
                return self.anew();
            }
            Message::Choose => {
                self.choosing = Some(String::new());
                return target::focus("catalog-target").into();
            }
            Message::Find(text) => self.choosing = Some(text),
            Message::Chosen(to) => {
                (self.target, self.choosing) = (Some(to), None);
                self.fit();
                return self.search();
            }
            Message::CloseChoose => self.choosing = None,
            Message::Go(route) => return Do::Go(route).into(),
            Message::Open(id, install) => {
                return Do::Go(Route::Project {
                    site: self.site,
                    id,
                    into: self.destination(),
                    install,
                    version: None,
                })
                .into();
            }
            Message::Copy(command) => {
                let text = if command {
                    self.command()
                } else {
                    let found = self.found.as_ref().and_then(|f| f.as_ref().ok());
                    let text = match self.site {
                        Site::Modrinth => {
                            serde_json::to_string_pretty(&found.map(|found| &found.hits))
                        }
                        Site::CurseForge => {
                            serde_json::to_string_pretty(&found.map(|found| &found.projects))
                        }
                    };
                    text.unwrap_or_default()
                };
                return Effect::from(Do::Run(iced::clipboard::write(text)))
                    .and_all(Effect::toast(Kind::Info, words::copied()));
            }
            Message::ByName => {
                self.by_name = Some(String::new());
                return target::focus(BY_NAME).into();
            }
            Message::Name(text) => self.by_name = Some(text),
            Message::Look(install) => return self.look(install, env),
            Message::Looked(install, found) => {
                if !std::mem::replace(&mut self.looking, false) {
                    return Effect::none();
                }
                match found {
                    Ok((id, version)) => {
                        self.by_name = None;
                        return Do::Go(Route::Project {
                            site: self.site,
                            id,
                            into: self.destination(),
                            install,
                            version,
                        })
                        .into();
                    }
                    Err(e) if curseforge::no_key(&e) => {
                        return Effect::toast(Kind::Warning, cf_words::no_key());
                    }
                    Err(e) => return Effect::toast(Kind::Error, clean(&e)),
                }
            }
            Message::Close => (self.by_name, self.looking) = (None, false),
        }
        Effect::none()
    }

    fn changed(&mut self, _: Changed, env: &Env) -> Effect<Message> {
        // What was installed is marked in the list
        if env.fixed.is_some() || self.found.is_none() {
            return Effect::none();
        }
        self.search()
    }

    fn key(&mut self, key: &Key, _: &Env) -> Effect<Message> {
        match key.as_ref() {
            Key::Character("/") => Do::Run(iced::widget::operation::focus(Id::new(FIND))).into(),
            _ => Effect::none(),
        }
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let target = self.target().map_or_else(
            || words::no_target().to_string(),
            |t| format!("{}: {} ({})", words::into(), sanitize(&t.name), t.about()),
        );
        let target = text_button(ui, target)
            .icon(Icon::Folder)
            .on_press(Message::Choose);
        let find = input::search(
            ui,
            FIND,
            match self.site {
                Site::Modrinth => words::search(),
                Site::CurseForge => cf_words::search(),
            },
            &self.query,
            320.0,
            Message::Typed,
        );
        let sorts = choices(self.site.sorts().iter().map(|sort| words::sort_by(sort)));
        let sort = select(
            ui,
            sorts.clone(),
            Some(sorts[self.sort].clone()),
            Message::Sort,
        );
        let bar = row![find, sort].spacing(8).align_y(Center);
        let types = words::types().into_iter().enumerate();
        let types = types.filter(|(n, _)| has(self.site, *n));
        let types = types.map(|(n, word)| (n, word, None));
        let sites = [Site::Modrinth, Site::CurseForge];
        let sites = sites.map(|site| (site, input::Segment::Word(site.title())));
        let sites = segments(ui, sites, self.site, Message::Site);
        let target = row![sites, target].spacing(8).align_y(Center);
        Header {
            actions: vec![
                text_button(ui, self.by_name_word())
                    .icon(Icon::Link)
                    .on_press(Message::ByName)
                    .into(),
                text_button(ui, words::copy_json())
                    .icon(Icon::Copy)
                    .ghost()
                    .on_press(Message::Copy(false))
                    .into(),
                icon_button(
                    ui,
                    Icon::Terminal,
                    words::copy_command(),
                    false,
                    Message::Copy(true),
                ),
                icon_button(
                    ui,
                    Icon::Import,
                    words::import_pack(),
                    false,
                    Message::Go(Route::InstanceImport),
                ),
            ],
            toolbar: Some(column![target, bar].spacing(8).into()),
            tabs: Some(input::tabs(ui, types, self.kind(), Message::Type)),
            ..Header::new(self.site.title())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        if matches!(&self.found, Some(Err(e)) if curseforge::no_key(e)) {
            return curseforge::needs_key(ui, Message::Browser);
        }
        let results = self.results(env);
        if ui.page_width() < 640.0 {
            return column![self.filters(env), results].spacing(16).into();
        }
        row![
            container(self.filters(env)).width(208),
            container(results).width(Fill)
        ]
        .spacing(24)
        .into()
    }

    fn dialog<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        let ui = &env.ui;
        if let Some(find) = &self.choosing {
            return Some(target::dialog(
                env,
                self.site,
                &self.targets,
                find,
                Message::Find,
                Message::Chosen,
                Message::CloseChoose,
            ));
        }
        let name = self.by_name.as_ref()?;
        let example = match self.site {
            Site::Modrinth => "sodium",
            Site::CurseForge => "jei",
        };
        let field = input::field(ui, BY_NAME, example, name, false, Message::Name)
            .font(ui.fonts.mono)
            .on_submit(Message::Look(true));
        let button = |word, message| {
            let on = (!self.looking).then_some(message);
            text_button(ui, word).on_press_maybe(on)
        };
        Some(Dialog {
            title: self.by_name_word().into(),
            body: input::labelled(
                ui,
                match self.site {
                    Site::Modrinth => words::by_name_label(),
                    Site::CurseForge => cf_words::by_name_label(),
                },
                field,
                Some(match self.site {
                    Site::Modrinth => words::by_name_help(),
                    Site::CurseForge => cf_words::by_name_help(),
                }),
                None,
            ),
            buttons: vec![
                button(strings::cancel(), Message::Close).into(),
                button(words::show(), Message::Look(false)).into(),
                button(words::install(), Message::Look(true))
                    .primary()
                    .into(),
            ],
            close: Message::Close,
            drawer: false,
        })
    }
}

impl Found {
    fn of(projects: Vec<cf::Project>, total: u64) -> Arc<Self> {
        Arc::new(Self {
            hits: projects.iter().map(curseforge::hit).collect(),
            total,
            projects,
        })
    }
}

fn icon_of(hit: &SearchHit) -> Option<Source> {
    let url = hit.icon_url.clone().filter(|u| !u.is_empty())?;
    Some(Source::Url(url))
}

impl Modrinth {
    fn by_name_word(&self) -> &'static str {
        match self.site {
            Site::Modrinth => words::by_name(),
            Site::CurseForge => cf_words::by_name(),
        }
    }

    fn filters<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let head = |word| ui.text(word).font(ui.fonts.medium);
        let games = choices(self.tags.games.iter().map(String::as_str));
        let hint = Choice(usize::MAX, words::add_version().into());
        let add = select(ui, games, Some(hint), Message::AddGame);
        let chosen = self.games.iter().map(|game| {
            text_button(ui, format!("{}  ×", sanitize(game)))
                .small()
                .on_press(Message::DropGame(game.clone()))
                .into()
        });
        let mut all = column![
            row![
                text_button(ui, words::fit()).small().on_press(Message::Fit),
                text_button(ui, words::drop_filters())
                    .small()
                    .ghost()
                    .on_press(Message::Drop)
            ]
            .spacing(4)
            .wrap(),
            head(words::game_version()),
            row(chosen).spacing(4).wrap(),
            add,
        ]
        .spacing(8);
        let loaders = loaders_of(self.site, self.kind());
        if !loaders.is_empty() {
            all = all.push(head(words::loader()));
            for name in loaders {
                let on = self.loaders.iter().any(|l| l == name);
                all = all.push(check(ui, name, on, move |on| {
                    Message::Loader(name.to_string(), on)
                }));
            }
            if self.target().is_some_and(|t| t.loaders == ["quilt"]) {
                all = all.push(ui.small(words::quilt_note()).color(ui.c.text_quiet));
            }
            if self.site == Site::CurseForge && self.games.is_empty() {
                all = all.push(ui.small(cf_words::loader_note()).color(ui.c.text_quiet));
            }
        }
        let sides = [words::client_side(), words::server_side()];
        let sides = sides.into_iter().enumerate();
        for (which, word) in sides.filter(|_| self.site == Site::Modrinth) {
            let sides = words::sides().into_iter().enumerate();
            let sides = sides.map(|(n, w)| (n, input::Segment::Word(w)));
            all = all
                .push(head(word))
                .push(segments(ui, sides, self.sides[which], move |n| {
                    Message::Side(which, n)
                }));
        }
        let limits = [(0, "10"), (1, "20"), (2, "50")];
        let limits = limits.map(|(n, w)| (n, input::Segment::Word(w)));
        all = all.push(head(words::per_page())).push(segments(
            ui,
            limits,
            self.limit,
            Message::Limit,
        ));
        let kind = TYPES[self.kind()].map_or("mod", |k| match k {
            ProjectType::Plugin => "mod",
            other => other.as_str(),
        });
        let categories = match self.site {
            Site::Modrinth => &self.tags.categories,
            Site::CurseForge => &self.cf_categories,
        };
        let mut categories = categories.iter().filter(|c| c.kind == kind).peekable();
        if categories.peek().is_some() {
            all = all.push(head(words::category()));
            for Category { id, name, .. } in categories {
                let on = self.categories.iter().any(|c| c == id);
                all = all.push(check(ui, name, on, move |on| {
                    Message::Category(id.clone(), on)
                }));
            }
        }
        all.into()
    }

    fn results<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let found = match &self.found {
            None => return feedback::loading_tiles(ui, 1, 6),
            Some(Err(e)) => {
                let again = text_button(ui, strings::try_again())
                    .icon(Icon::Refresh)
                    .on_press(Message::Again);
                let title = match self.site {
                    Site::Modrinth => words::no_answer(),
                    Site::CurseForge => cf_words::no_answer(),
                };
                return feedback::failed(ui, title, e, vec![again.into()]);
            }
            Some(Ok(found)) => found,
        };
        if found.hits.is_empty() {
            let drop = text_button(ui, words::drop_filters())
                .primary()
                .on_press(Message::Drop);
            return feedback::empty(
                ui,
                block("chest"),
                words::nothing(),
                words::nothing_text(),
                vec![drop.into()],
            );
        }
        let limit = u64::from(LIMITS[self.limit]);
        let shown = match self.site {
            Site::Modrinth => found.total,
            Site::CurseForge => found.total.min(MAX_RESULTS.into()),
        };
        let pages = shown.div_ceil(limit).max(1);
        let page = self.page;
        let step = |word, to: Option<u32>| {
            let to = to.filter(|_| !self.searching).map(Message::Page);
            text_button(ui, word).small().on_press_maybe(to)
        };
        let next = (u64::from(page) + 1 < pages).then_some(page + 1);
        let pager = row![
            step(words::previous(), page.checked_sub(1)),
            ui.muted(words::page_of(page + 1, pages)),
            step(words::next(), next)
        ]
        .spacing(12)
        .align_y(Center);
        let status = if self.searching {
            words::loading().to_string()
        } else {
            words::found(found.total)
        };
        let rows = found.hits.iter().map(|hit| self.hit(env, hit));
        column![ui.muted(status), list(ui, rows), pager]
            .spacing(12)
            .into()
    }

    fn hit<'a>(&'a self, env: &'a Env, hit: &'a SearchHit) -> Element<'a, Message> {
        let ui = &env.ui;
        let own = icon_of(hit).and_then(|source| env.images.get(&source));
        let mark = own.unwrap_or_else(|| block("unknown"));
        let installed = self.installed.contains(&hit.project_id);
        let title = row![
            clamp(ui, clean(&hit.title), 1).font(ui.fonts.bold).shrink(),
            clamp(ui, clean(&hit.author), 1)
                .size(ui.sm())
                .color(ui.c.text_quiet)
                .shrink(),
            space().width(Fill),
        ]
        .spacing(8)
        .align_y(Center);
        let tags = hit.display_categories.iter().take(4);
        let tags = tags.map(|c| badge(ui, None, None, c.as_str()));
        let about = format!(
            "{} · {}",
            words::downloads(hit.downloads),
            clean(hit.date_modified.get(..10).unwrap_or(""))
        );
        let body = column![
            title,
            clamp(ui, clean(&hit.description), 2).color(ui.c.text_muted),
            row![ui.small(about).color(ui.c.text_quiet), row(tags).spacing(4)]
                .spacing(12)
                .align_y(Center)
        ]
        .spacing(4)
        .width(Fill);
        let action: Element<'a, Message> = if installed {
            badge(
                ui,
                Some(ui.c.success),
                Some(Icon::Check),
                words::installed(),
            )
        } else {
            text_button(ui, words::install())
                .small()
                .icon(Icon::Download)
                .on_press(Message::Open(hit.project_id.clone(), true))
                .into()
        };
        let content = row![slot(ui, 64.0, picture(mark, 64.0)), body, action]
            .spacing(12)
            .align_y(Center);
        let open = Some(Message::Open(hit.project_id.clone(), false));
        surface(ui, content, None, 0.0, open)
            .padding([ui.size.row_y, 8.0])
            .into()
    }
}

#[cfg(test)]
impl Modrinth {
    /// The user comes here by this route, and these targets are read.
    pub fn arrive(&mut self, route: &Route, targets: Vec<Target>, env: &Env) {
        let _ = self.open(route, env);
        let _ = self.update(Message::Targets(targets), env);
    }

    /// The type, the target and the filters of game and loader.
    pub fn chosen(
        &self,
    ) -> (
        Option<ProjectType>,
        Option<Destination>,
        &[String],
        &[String],
    ) {
        (
            TYPES[self.kind()],
            self.destination(),
            &self.games,
            &self.loaders,
        )
    }

    pub fn told(&self) -> String {
        self.command()
    }

    /// As if these had been found on CurseForge.
    pub fn show_curseforge(&mut self, projects: Vec<cf::Project>, env: &Env) {
        let marks = projects.iter().take(1).map(|p| p.id.to_string()).collect();
        let _ = self.update(Message::Installed(self.asked, marks), env);
        let categories = [("420", "Storage"), ("421", "Library"), ("422", "World Gen")];
        let categories = categories.map(|(id, name)| Category {
            kind: "mod".into(),
            id: id.into(),
            name: name.into(),
        });
        let _ = self.update(Message::Categories(categories.to_vec()), env);
        let _ = self.update(
            Message::Found(self.asked, Ok(Found::of(projects, 48_231))),
            env,
        );
    }

    pub fn fail(&mut self, e: &str, env: &Env) {
        let _ = self.update(Message::Found(self.asked, Err(e.into())), env);
    }

    /// As if these had been found.
    pub fn show(&mut self, targets: Vec<Target>, hits: Vec<SearchHit>, env: &Env) {
        let _ = self.update(Message::Targets(targets), env);
        let installed = hits.iter().take(1).map(|h| h.project_id.clone()).collect();
        let _ = self.update(Message::Installed(self.asked, installed), env);
        let found = Found {
            total: 240,
            hits,
            projects: Vec::new(),
        };
        let tags = Tags {
            games: vec!["1.21.1".into(), "1.20.1".into()],
            categories: ["adventure", "optimization", "technology", "utility"]
                .map(|c| Category {
                    kind: "mod".into(),
                    id: c.into(),
                    name: c.into(),
                })
                .to_vec(),
        };
        let _ = self.update(Message::Tags(Ok(tags)), env);
        let _ = self.update(Message::Found(self.asked, Ok(Arc::new(found))), env);
    }
}
