//! A new instance: version and loader, name and icon, the rest.

use std::sync::Arc;

use iced::widget::{column, container, row, scrollable, space, text_editor};
use iced::{Center, Fill, Task};
use rmlib::extra::instances::{Instances, LaunchSettings, Loader};
use rmlib::extra::profiles::InstanceConfig;

use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::pick::{self, Ask};
use crate::gui::route::{Route, Section};
use crate::gui::rules;
use crate::gui::strings;
use crate::gui::strings::path as paths;
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::button::text_button;
use crate::gui::widgets::data::badge;
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::forms;
use crate::gui::widgets::icon_grid::{Icons, ensure, icon_grid};
use crate::gui::widgets::input::{self, Segment, segments, select};
use crate::gui::widgets::path;
use crate::gui::widgets::{Element, picture, rule, slot};
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error, versions};

const FIND: &str = "new-find";
const NAME: &str = "new-name";

#[derive(Default)]
pub struct InstanceNew {
    /// The version the page was opened for.
    wanted: Option<String>,
    step: Step,
    loaded: Option<Result<(), String>>,
    asked: u64,
    versions: Vec<Version>,
    /// The version list could not be fetched: only the installed are there.
    offline: bool,
    taken: Vec<String>,
    accounts: Vec<Account>,
    icons: Icons,
    find: String,
    snapshots: bool,
    old: bool,
    pub form: Form,
    /// The releases of each loader for the chosen version, once known.
    builds: Option<Vec<(Loader, Vec<String>)>>,
    /// The errors are shown: the user tried to go on.
    tried: bool,
    advanced: bool,
    env_text: text_editor::Content,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    #[default]
    Version,
    Name,
    Options,
}

/// What the user chose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Form {
    pub version: String,
    pub loader: Option<Loader>,
    /// Empty: the latest at the first launch.
    pub build: String,
    /// Empty until the user types: then it is made of loader and version.
    pub name: String,
    pub icon: Option<String>,
    /// As typed; empty for the default.
    pub ram: String,
    pub account: Option<Account>,
    pub username: String,
    pub ely: bool,
    /// How many automatic backups of worlds to keep.
    pub backups: Option<String>,
    pub java: String,
    pub window: String,
    pub jvm_args: String,
    pub game_args: String,
    pub wrapper: String,
    pub env: String,
    pub betafix: bool,
    pub spawn_path: String,
    pub versions: String,
    pub assets: String,
    pub libs: String,
    pub auth_path: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub id: String,
    pub kind: String,
    pub date: String,
    pub installed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub name: String,
    pub ely: bool,
}

impl std::fmt::Display for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.name.is_empty() {
            return f.write_str(strings::no_account());
        }
        let kind = if self.ely {
            strings::ely()
        } else {
            strings::microsoft()
        };
        write!(f, "{} · {kind}", sanitize(&self.name))
    }
}

/// A release of a loader to choose, or the latest.
#[derive(Clone, Debug, PartialEq)]
struct Build(String);

impl std::fmt::Display for Build {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.0.is_empty() {
            f.write_str(strings::latest_build())
        } else {
            f.write_str(&sanitize(&self.0))
        }
    }
}

/// What the page starts with.
#[derive(Clone, Debug, Default)]
pub struct Start {
    pub versions: Vec<Version>,
    pub offline: bool,
    pub taken: Vec<String>,
    pub accounts: Vec<Account>,
    pub icons: Icons,
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, Outcome<Arc<Start>>),
    Builds(String, Arc<Vec<(Loader, Vec<String>)>>),
    Reload,
    Find(String),
    Snapshots(bool),
    Old(bool),
    Version(String),
    Loader(Option<Loader>),
    Build(String),
    Name(String),
    Icon(Option<String>),
    Ram(String),
    Account(Account),
    Username(String),
    Ely(bool),
    Backups(Option<String>),
    Java(String),
    Window(String),
    JvmArgs(String),
    GameArgs(String),
    Wrapper(String),
    Env(text_editor::Action),
    Betafix(bool),
    Folder(Folder, String),
    /// The picker of a folder, or of Java.
    Browse(Option<Folder>),
    Picked(Option<Folder>, crate::gui::pick::Picked),
    Advanced,
    Back,
    Next,
    Create,
    Copy,
    Go(Route),
}

#[derive(Clone, Copy, Debug)]
pub enum Folder {
    Spawn,
    Versions,
    Assets,
    Libs,
    Accounts,
}

/// What is wrong with the form, field by field.
#[derive(Debug, Default, PartialEq)]
pub struct Wrong {
    pub name: Option<String>,
    pub ram: Option<String>,
    pub window: Option<String>,
    pub jvm_args: Option<String>,
    pub game_args: Option<String>,
    pub wrapper: Option<String>,
    pub env: Option<String>,
    pub backups: Option<String>,
}

fn some(text: &str) -> Option<String> {
    Some(text.trim().to_string()).filter(|t| !t.is_empty())
}

impl Form {
    fn loader_name(&self) -> &'static str {
        strings::loader_name(self.loader.map(|l| l.id()))
    }

    /// `Fabric 1.21.1`, with a number if there is one already.
    pub fn name(&self, taken: &[String]) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        let base = format!("{} {}", self.loader_name(), self.version);
        let base = rmlib::extra::instances::sanitize_name(&base);
        let mut name = base.clone();
        let mut number = 2;
        while taken
            .iter()
            .any(|t| t.to_lowercase() == name.to_lowercase())
        {
            name = format!("{base} ({number})");
            number += 1;
        }
        name
    }

    /// The settings of launches that the instance keeps.
    fn settings(&self) -> Result<LaunchSettings, Box<Wrong>> {
        let mut wrong = Wrong::default();
        let window = rules::window(&self.window).unwrap_or_else(|e| {
            wrong.window = Some(e.into());
            None
        });
        let env = rules::env_lines(&self.env).unwrap_or_else(|e| {
            wrong.env = Some(e);
            Vec::new()
        });
        let settings = LaunchSettings {
            wrapper: some(&self.wrapper),
            env: env.into_iter().collect(),
            window: window.map(|(width, height)| rmlib::core::run::Resolution { width, height }),
        };
        // The same checks as when it is stored
        if let Err(e) = settings.apply(&mut Default::default()) {
            wrong.wrapper = Some(error(e));
        }
        if wrong == Wrong::default() {
            Ok(settings)
        } else {
            Err(Box::new(wrong))
        }
    }

    pub fn wrong(&self, taken: &[String]) -> Wrong {
        let mut wrong = self.settings().err().map_or_else(Wrong::default, |w| *w);
        wrong.name = rules::name_error(&self.name(taken), taken);
        if some(&self.ram).is_some() && rules::memory(&self.ram).is_none() {
            wrong.ram = Some(strings::memory_wrong().into());
        }
        wrong.jvm_args = rules::args_error(&self.jvm_args);
        wrong.game_args = rules::args_error(&self.game_args);
        let keep = self.backups.as_ref();
        if keep.is_some_and(|k| !k.trim().parse::<u32>().is_ok_and(|k| k > 0)) {
            wrong.backups = Some(strings::backups_wrong().into());
        }
        wrong
    }

    fn config(&self) -> InstanceConfig {
        let build = some(&self.build).unwrap_or_else(|| "latest".into());
        let loader = |one| (self.loader == Some(one)).then(|| build.clone());
        let path = |text: &str| some(text).map(musutils::fs::expand);
        let account = self.account.as_ref().filter(|a| !a.name.is_empty());
        InstanceConfig {
            version_id: Some(self.version.clone()),
            fabric: loader(Loader::Fabric),
            quilt: loader(Loader::Quilt),
            neoforge: loader(Loader::NeoForge),
            forge: loader(Loader::Forge),
            ram: rules::memory(&self.ram),
            java: some(&self.java).map(|j| crate::cli::commands::instance::java_setting(j.into())),
            profile: account.map(|_| true),
            username: account
                .map(|a| a.name.clone())
                .or_else(|| some(&self.username)),
            ely: self.ely.then_some(true),
            betafix: self.betafix.then_some(true),
            jvm_args: some(&self.jvm_args),
            game_args: some(&self.game_args),
            spawn_path: path(&self.spawn_path),
            versions: path(&self.versions),
            assets: path(&self.assets),
            libs: path(&self.libs),
            auth_path: path(&self.auth_path),
            ..InstanceConfig::default()
        }
    }

    /// `rml instance create` with the same choices.
    pub fn args(&self, name: &str) -> Vec<String> {
        let mut args: Vec<String> = ["instance", "create", name, "--version", &self.version]
            .map(String::from)
            .to_vec();
        if let Some(loader) = self.loader {
            args.push(format!("--{}", loader.id()));
            args.extend(some(&self.build));
        }
        let account = self.account.as_ref().filter(|a| !a.name.is_empty());
        let flags = [
            ("--icon", self.icon.clone()),
            ("--ram", rules::memory(&self.ram)),
            ("--profile", account.map(|a| a.name.clone())),
            (
                "--username",
                some(&self.username).filter(|_| account.is_none()),
            ),
            ("--java", some(&self.java)),
            ("--window", some(&self.window)),
            ("--jvm-args", some(&self.jvm_args)),
            ("--game-args", some(&self.game_args)),
            ("--wrapper", some(&self.wrapper)),
            ("--backup-worlds", self.backups.clone()),
            ("--spawn-path", some(&self.spawn_path)),
            ("--versions", some(&self.versions)),
            ("--assets", some(&self.assets)),
            ("--libs", some(&self.libs)),
            ("--auth-path", some(&self.auth_path)),
        ];
        for (flag, value) in flags {
            args.extend(value.map(|v| format!("{flag}={v}")));
        }
        for line in self.env.lines().map(str::trim).filter(|l| !l.is_empty()) {
            args.push(format!("--env={line}"));
        }
        args.extend(self.ely.then(|| "--ely".to_string()));
        args.extend(self.betafix.then(|| "--betafix".to_string()));
        args
    }
}

/// Makes the instance with all that goes with it, or nothing of it.
fn create(instances: &Instances, name: &str, form: &Form) -> Outcome<String> {
    let settings = form.settings().map_err(|_| strings::internal_error())?;
    let instance = instances.create(name, &form.config()).map_err(error)?;
    let rest = || {
        if settings != LaunchSettings::default() {
            instances.set_launch_settings(&instance.name, &settings)?;
        }
        #[cfg(feature = "resman-worlds")]
        if let Some(keep) = form.backups.as_ref().and_then(|k| k.trim().parse().ok()) {
            instances.set_world_backup_keep(&instance.name, Some(keep))?;
        }
        if let Some(icon) = &form.icon {
            // A failure shows below, as that of the icon itself
            let _ = ensure(icon);
            instances.set_icon(&instance.name, Some(icon))?;
        }
        Ok::<_, rmlib::extra::instances::InstanceError>(())
    };
    if let Err(e) = rest() {
        let _ = instances.delete(&instance.name);
        return Err(error(e));
    }
    Ok(strings::created(&sanitize(&instance.name)))
}

fn kind_word(kind: &str) -> &str {
    match kind {
        "snapshot" => "snapshot",
        "old_beta" => "beta",
        "old_alpha" => "alpha",
        _ => "",
    }
}

/// Versions, instances, accounts and icons; in tests only what is given.
async fn start(instances: Outcome<Instances>, tested: bool) -> Outcome<Arc<Start>> {
    let remote = if tested {
        Err(strings::offline_here().to_string())
    } else {
        rmlib::core::version::fetch_list().await.map_err(error)
    };
    let work = move || {
        let instances = instances?;
        let mut found = Start {
            taken: instances.names().map_err(error)?,
            ..Start::default()
        };
        let mut here = Vec::new();
        if !tested {
            let paths = rmlib::core::config::Paths::load().map_err(error)?;
            here = versions::installed(&paths.versions_pathbuf());
            use rmlib::extra::profiles::{ProfileKind, list_profiles};
            for (kind, ely) in [(ProfileKind::Ms, false), (ProfileKind::Ely, true)] {
                for name in list_profiles(kind).map_err(error)? {
                    found.accounts.push(Account { name, ely });
                }
            }
            found.icons = Icons::read();
        }
        match remote {
            Ok(list) => {
                for version in list {
                    let text = |key: &str| version[key].as_str().unwrap_or("").to_string();
                    let id = text("id");
                    let date = text("releaseTime");
                    found.versions.push(Version {
                        installed: here.contains(&id),
                        kind: text("type"),
                        date: date.chars().take(10).collect(),
                        id,
                    });
                }
            }
            Err(e) if here.is_empty() => return Err(e),
            Err(_) => {
                found.offline = true;
                found.versions = here
                    .into_iter()
                    .map(|id| Version {
                        id,
                        kind: "release".into(),
                        date: String::new(),
                        installed: true,
                    })
                    .collect();
            }
        }
        Ok(Arc::new(found))
    };
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|_| Err(strings::internal_error().into()))
        .map_err(|e| clean(&e))
}

/// The releases of every loader of this build for `version`.
async fn builds(version: String) -> Vec<(Loader, Vec<String>)> {
    #[allow(unused_mut)]
    let mut found = Vec::new();
    #[cfg(feature = "forge")]
    let forge = tokio::spawn({
        let version = version.clone();
        async move { rmlib::extra::forge::fetch_list(&version).await }
    });
    #[cfg(feature = "fabric")]
    {
        let list = rmlib::extra::fabric::fetch_list(&version).await;
        found.push((Loader::Fabric, list.unwrap_or_default()));
    }
    #[cfg(feature = "quilt")]
    {
        let list = rmlib::extra::quilt::fetch_list(&version).await;
        found.push((Loader::Quilt, list.unwrap_or_default()));
    }
    #[cfg(feature = "neoforge")]
    {
        let list = rmlib::extra::neoforge::fetch_list(&version).await;
        found.push((Loader::NeoForge, list.unwrap_or_default()));
    }
    #[cfg(feature = "forge")]
    {
        let list = forge.await.ok().and_then(Result::ok);
        found.push((Loader::Forge, list.unwrap_or_default()));
    }
    let _ = version;
    found
}

impl InstanceNew {
    fn load(&mut self, env: &Env) -> Effect<Message> {
        self.asked += 1;
        let (asked, instances, tested) = (self.asked, env.instances(), env.fixed.is_some());
        Do::Run(Task::future(async move {
            Message::Loaded(asked, start(instances(), tested).await)
        }))
        .into()
    }

    fn choose(&mut self, version: String, env: &Env) -> Effect<Message> {
        self.form.version = version.clone();
        self.form.build.clear();
        self.builds = None;
        if env.fixed.is_some() {
            return Effect::none();
        }
        Do::Run(Task::future(async move {
            let found = builds(version.clone()).await;
            Message::Builds(version, Arc::new(found))
        }))
        .into()
    }

    fn shown(&self) -> impl Iterator<Item = &Version> {
        let find = self.find.to_lowercase();
        self.versions.iter().filter(move |v| {
            let kind = v.kind == "release"
                || v.id == self.form.version
                || self.snapshots && v.kind == "snapshot"
                || self.old && v.kind.starts_with("old");
            kind && v.id.to_lowercase().contains(&find)
        })
    }
}

impl Page for InstanceNew {
    type Message = Message;

    fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
        let wanted = match route {
            Route::InstanceOf(version) => Some(version.clone()),
            _ => None,
        };
        *self = Self {
            asked: self.asked,
            wanted,
            ..Self::default()
        };
        self.load(env)
    }

    fn changed(&mut self, _: Changed, _: &Env) -> Effect<Message> {
        Effect::none()
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Loaded(asked, _) if asked != self.asked => {}
            Message::Loaded(_, Err(e)) => self.loaded = Some(Err(e)),
            Message::Loaded(_, Ok(start)) => {
                let start = Arc::unwrap_or_clone(start);
                self.versions = start.versions;
                self.offline = start.offline;
                self.taken = start.taken;
                self.accounts = start.accounts;
                self.icons = start.icons;
                self.loaded = Some(Ok(()));
                let wanted = self.wanted.take();
                let wanted = self
                    .versions
                    .iter()
                    .find(|v| Some(&v.id) == wanted.as_ref());
                let release = self.versions.iter().find(|v| v.kind == "release");
                if let Some(first) = wanted.or(release).or(self.versions.first()) {
                    let id = first.id.clone();
                    let mut effect = self.choose(id, env);
                    let icons = self.icons.pictures().map(Do::Image);
                    effect.0.extend(icons);
                    return effect;
                }
            }
            Message::Builds(version, builds) => {
                if version == self.form.version {
                    let builds = Arc::unwrap_or_clone(builds);
                    let none = builds
                        .iter()
                        .any(|(l, list)| Some(*l) == self.form.loader && list.is_empty());
                    if none {
                        self.form.loader = None;
                    }
                    self.builds = Some(builds);
                }
            }
            Message::Reload => {
                self.loaded = None;
                return self.load(env);
            }
            Message::Find(text) => self.find = text,
            Message::Snapshots(on) => self.snapshots = on,
            Message::Old(on) => self.old = on,
            Message::Version(id) => return self.choose(id, env),
            Message::Loader(loader) => {
                self.form.loader = loader;
                self.form.build.clear();
            }
            Message::Build(build) => self.form.build = build,
            Message::Name(text) => self.form.name = text,
            Message::Icon(icon) => self.form.icon = icon,
            Message::Ram(ram) => self.form.ram = ram,
            Message::Account(account) => {
                self.form.ely = account.ely;
                self.form.account = Some(account).filter(|a| !a.name.is_empty());
            }
            Message::Username(text) => self.form.username = text,
            Message::Ely(on) => self.form.ely = on,
            Message::Backups(keep) => self.form.backups = keep,
            Message::Java(text) => self.form.java = text,
            Message::Window(text) => self.form.window = text,
            Message::JvmArgs(text) => self.form.jvm_args = text,
            Message::GameArgs(text) => self.form.game_args = text,
            Message::Wrapper(text) => self.form.wrapper = text,
            Message::Env(action) => {
                self.env_text.perform(action);
                self.form.env = self.env_text.text();
            }
            Message::Betafix(on) => self.form.betafix = on,
            Message::Browse(folder) => {
                let ask = match folder {
                    None => Ask::file(strings::java_field()),
                    Some(_) => Ask::folder(paths::folder()),
                };
                return pick::ask(env, ask, move |picked| Message::Picked(folder, picked));
            }
            Message::Picked(folder, picked) => {
                return pick::then(picked, |path| {
                    let message = match folder {
                        None => Message::Java(path),
                        Some(folder) => Message::Folder(folder, path),
                    };
                    self.update(message, env)
                });
            }
            Message::Folder(folder, text) => {
                let field = match folder {
                    Folder::Spawn => &mut self.form.spawn_path,
                    Folder::Versions => &mut self.form.versions,
                    Folder::Assets => &mut self.form.assets,
                    Folder::Libs => &mut self.form.libs,
                    Folder::Accounts => &mut self.form.auth_path,
                };
                *field = text;
            }
            Message::Advanced => self.advanced = !self.advanced,
            Message::Back => {
                self.step = match self.step {
                    Step::Options => Step::Name,
                    _ => Step::Version,
                };
            }
            Message::Next => match self.step {
                Step::Version if !self.form.version.is_empty() => self.step = Step::Name,
                Step::Name => {
                    self.tried = true;
                    if self.form.wrong(&self.taken).name.is_none() {
                        (self.step, self.tried) = (Step::Options, false);
                    }
                }
                _ => {}
            },
            Message::Create => {
                self.tried = true;
                if self.form.version.is_empty() {
                    self.step = Step::Version;
                    return Effect::none();
                }
                let wrong = self.form.wrong(&self.taken);
                if wrong.name.is_some() {
                    self.step = Step::Name;
                    return Effect::none();
                }
                if wrong != Wrong::default() {
                    (self.step, self.advanced) = (Step::Options, true);
                    return Effect::none();
                }
                let name = self.form.name(&self.taken);
                let (form, instances) = (self.form.clone(), env.instances());
                let title = strings::creating(&sanitize(&name));
                let key = crate::gui::games::Spec::instance_key(&name);
                // Another Create before this one is done must not take the same
                self.taken.push(name.clone());
                let work = move || create(&instances()?, &name, &form);
                let job = Job::files(title, Changed::Library, work).holds(key);
                return Effect::from(Do::Start(job)).and(Do::Go(Route::Section(Section::Library)));
            }
            Message::Copy => {
                let line = rules::command_line(&self.form.args(&self.form.name(&self.taken)));
                return Effect::from(Do::Run(iced::clipboard::write(line))).and(Do::Toast(
                    crate::gui::widgets::feedback::Toast::new(Kind::Success, strings::copied()),
                ));
            }
            Message::Go(route) => return Do::Go(route).into(),
        }
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let library = (
            Section::Library.title().to_string(),
            Route::Section(Section::Library),
        );
        Header {
            crumbs: vec![library],
            actions: vec![
                text_button(ui, strings::import_instead())
                    .icon(Icon::Import)
                    .ghost()
                    .on_press(Message::Go(Route::InstanceImport))
                    .into(),
            ],
            ..Header::new(strings::new_instance())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        match &self.loaded {
            None => return feedback::loading_tiles(ui, 1, 4),
            Some(Err(e)) => {
                let again = text_button(ui, strings::try_again())
                    .icon(Icon::Refresh)
                    .on_press(Message::Reload);
                return feedback::failed(ui, strings::versions_failed(), e, vec![again.into()]);
            }
            Some(Ok(())) => {}
        }
        let wrong = if self.tried {
            self.form.wrong(&self.taken)
        } else {
            Wrong::default()
        };
        let step = match self.step {
            Step::Version => self.version_step(env),
            Step::Name => self.name_step(env, wrong.name),
            Step::Options => self.options_step(env, wrong),
        };
        let back = text_button(ui, strings::back())
            .on_press_maybe((self.step != Step::Version).then_some(Message::Back));
        let next: Element<'a, Message> = if self.step == Step::Options {
            text_button(ui, strings::create_instance())
                .icon(Icon::Plus)
                .primary()
                .on_press(Message::Create)
                .into()
        } else {
            text_button(ui, strings::next())
                .primary()
                .on_press(Message::Next)
                .into()
        };
        let foot = row![back, space().width(Fill), next].align_y(Center);
        let main = column![steps(env, self.step), step, rule(ui), foot].spacing(20);
        forms::split(ui, main.into(), self.side(env))
    }
}

fn steps<'a>(env: &'a Env, now: Step) -> Element<'a, Message> {
    let ui = &env.ui;
    let names = [
        (Step::Version, "1", strings::step_version()),
        (Step::Name, "2", strings::step_name()),
        (Step::Options, "3", strings::step_options()),
    ];
    let mut content: Vec<Element<'a, Message>> = Vec::new();
    for (step, number, name) in names {
        if !content.is_empty() {
            content.push(container(rule(ui)).width(Fill).into());
        }
        let on = step == now;
        let (ground, ink, edge) = if on {
            (ui.c.accent, ui.c.on_accent, ui.c.accent)
        } else {
            (ui.c.bg, ui.c.text_muted, ui.c.line_strong)
        };
        let radius = ui.size.radius_small().min(4.0);
        let mark = container(ui.small(number).color(ink))
            .center(26)
            .style(move |_| container::Style {
                background: Some(ground.into()),
                border: crate::gui::widgets::border(edge, radius),
                ..container::Style::default()
            });
        let color = if on { ui.c.text } else { ui.c.text_quiet };
        let name = ui.small(name).color(color);
        content.push(row![mark, name].spacing(8).align_y(Center).into());
    }
    row(content).spacing(12).align_y(Center).into()
}

impl InstanceNew {
    fn version_step<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let find = input::field(
            ui,
            FIND,
            strings::version_find(),
            &self.find,
            false,
            Message::Find,
        );
        let filters = row![
            find,
            forms::check(
                ui,
                strings::snapshot_versions(),
                self.snapshots,
                Message::Snapshots
            ),
            forms::check(ui, strings::old_versions(), self.old, Message::Old),
        ]
        .spacing(12)
        .align_y(Center);
        let mut rows: Vec<Element<'a, Message>> = Vec::new();
        for version in self.shown().take(200) {
            let kind = kind_word(&version.kind);
            let kind = (!kind.is_empty()).then(|| badge(ui, Some(ui.c.warning), None, kind));
            let installed = version
                .installed
                .then(|| badge(ui, Some(ui.c.success), None, strings::installed_word()));
            let line = row![
                ui.text(sanitize(&version.id)).font(ui.fonts.medium),
                kind,
                space().width(Fill),
                installed,
                ui.small(version.date.as_str()).color(ui.c.text_muted)
            ]
            .spacing(12)
            .align_y(Center);
            let chosen = version.id == self.form.version;
            let press = Message::Version(version.id.clone());
            rows.push(forms::choice_row(ui, line, chosen, press));
        }
        let list: Element<'a, Message> = if rows.is_empty() {
            container(ui.muted(strings::no_version_matches()))
                .padding(12)
                .into()
        } else {
            scrollable(column(rows)).into()
        };
        let (line, radius) = (ui.c.line, ui.size.radius);
        let list = container(list)
            .width(Fill)
            .max_height(272)
            .padding(1)
            .style(move |_| container::Style {
                border: crate::gui::widgets::border(line, radius),
                ..container::Style::default()
            });
        let available = |loader: Loader| {
            let builds = self.builds.as_ref();
            builds.is_none_or(|b| b.iter().any(|(l, list)| *l == loader && !list.is_empty()))
        };
        let loaders = std::iter::once(None)
            .chain(Loader::ALL.into_iter().filter(|l| available(*l)).map(Some))
            .map(|l| {
                let word = match l {
                    None => strings::no_loader(),
                    Some(l) => strings::loader_name(Some(l.id())),
                };
                (l, Segment::Word(word))
            });
        let loaders = segments(ui, loaders, self.form.loader, Message::Loader);
        let missing: Vec<&str> = Loader::ALL
            .into_iter()
            .filter(|l| !available(*l))
            .map(|l| strings::loader_name(Some(l.id())))
            .collect();
        let help = if missing.is_empty() {
            strings::loader_help().to_string()
        } else {
            strings::not_available(&self.form.version, &missing)
        };
        let loader = column![
            ui.sized(strings::mod_loader(), ui.sm())
                .font(ui.fonts.medium),
            loaders,
            ui.small(help).color(ui.c.text_quiet)
        ]
        .spacing(6);
        let build = self.form.loader.map(|chosen| {
            let found = self.builds.iter().flatten().filter(|(l, _)| *l == chosen);
            let builds = found.flat_map(|(_, list)| list.iter().cloned());
            let options: Vec<Build> = std::iter::once(String::new())
                .chain(builds)
                .map(Build)
                .collect();
            let chosen = Some(Build(self.form.build.clone()));
            let pick = select(ui, options, chosen, |b: Build| Message::Build(b.0));
            column![
                ui.sized(strings::loader_version(), ui.sm())
                    .font(ui.fonts.medium),
                pick
            ]
            .spacing(6)
        });
        let offline = self
            .offline
            .then(|| ui.small(strings::only_installed()).color(ui.c.warning.text));
        column![filters, offline, list, loader, build]
            .spacing(16)
            .into()
    }

    fn name_step<'a>(&'a self, env: &'a Env, wrong: Option<String>) -> Element<'a, Message> {
        let ui = &env.ui;
        // What is wrong with a typed name is said at once
        let wrong = wrong.or_else(|| {
            let typed = !self.form.name.is_empty();
            typed
                .then(|| rules::name_error(&self.form.name, &self.taken))
                .flatten()
        });
        let name = if self.form.name.is_empty() {
            self.form.name(&self.taken)
        } else {
            self.form.name.clone()
        };
        let field = input::field(
            ui,
            NAME,
            strings::name(),
            &name,
            wrong.is_some(),
            Message::Name,
        );
        let below = match wrong {
            Some(wrong) => ui.small(wrong).color(ui.c.error.text),
            None => ui.small(strings::name_help()).color(ui.c.text_quiet),
        };
        let name = column![
            ui.sized(strings::name(), ui.sm()).font(ui.fonts.medium),
            field,
            below
        ]
        .spacing(6);
        let grid = icon_grid(
            ui,
            &env.images,
            &self.icons,
            self.form.icon.as_deref(),
            Message::Icon,
        );
        let icons = column![
            ui.sized(strings::icon(), ui.sm()).font(ui.fonts.medium),
            grid
        ]
        .spacing(6);
        column![name, icons].spacing(16).into()
    }

    fn options_step<'a>(&'a self, env: &'a Env, wrong: Wrong) -> Element<'a, Message> {
        let ui = &env.ui;
        let form = &self.form;
        let ram = input::field(
            ui,
            "new-ram",
            "4G",
            &form.ram,
            wrong.ram.is_some(),
            Message::Ram,
        );
        let accounts: Vec<Account> = std::iter::once(Account {
            name: String::new(),
            ely: false,
        })
        .chain(self.accounts.iter().cloned())
        .collect();
        let account = form.account.clone().unwrap_or_else(|| accounts[0].clone());
        let keep = form.backups.as_ref().map(|keep| {
            let field = input::field(ui, "new-keep", "5", keep, wrong.backups.is_some(), |k| {
                Message::Backups(Some(k))
            });
            container(field).width(96)
        });
        let backups = row![
            crate::gui::widgets::input::switch(ui, strings::on(), form.backups.is_some(), |on| {
                Message::Backups(on.then(|| "5".into()))
            }),
            keep
        ]
        .spacing(12)
        .align_y(Center);
        let mut rows = vec![
            forms::setting(
                ui,
                strings::memory(),
                strings::memory_default(),
                container(ram).width(120),
                wrong.ram,
            ),
            forms::setting(
                ui,
                strings::account(),
                strings::who_plays(),
                select(ui, accounts, Some(account), Message::Account),
                None,
            ),
        ];
        if form.account.is_none() {
            rows.push(forms::setting(
                ui,
                strings::nickname(),
                strings::nickname_default(),
                input::field(
                    ui,
                    "new-nick",
                    "MusPlayer",
                    &form.username,
                    false,
                    Message::Username,
                ),
                None,
            ));
        }
        rows.push(forms::setting(
            ui,
            strings::ely(),
            strings::ely_about(),
            crate::gui::widgets::input::switch(ui, strings::on(), form.ely, Message::Ely),
            None,
        ));
        if cfg!(feature = "resman-worlds") {
            rows.push(forms::setting(
                ui,
                strings::backups(),
                strings::backups_about(),
                backups,
                wrong.backups.clone(),
            ));
        }
        let advanced = text_button(ui, strings::advanced_new())
            .icon(if self.advanced {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            })
            .ghost()
            .on_press(Message::Advanced);
        let more = self.advanced.then(|| {
            let text = |label: &'static str,
                        id: &'static str,
                        hint: &'static str,
                        value: &'a str,
                        wrong: Option<String>,
                        message: fn(String) -> Message| {
                let field = input::field(ui, id, hint, value, wrong.is_some(), message);
                let wrong = wrong.map(|w| ui.small(w).color(ui.c.error.text));
                column![ui.sized(label, ui.sm()).font(ui.fonts.medium), field, wrong].spacing(6)
            };
            let folder = |label: &'static str,
                          id: &'static str,
                          hint: &'static str,
                          value: &'a str,
                          which: Folder| {
                let field = input::field(ui, id, hint, value, false, move |t| {
                    Message::Folder(which, t)
                });
                let field = path::with_browse(ui, field, Message::Browse(Some(which)));
                column![ui.sized(label, ui.sm()).font(ui.fonts.medium), field].spacing(6)
            };
            let env_wrong = wrong.env.map(|w| ui.small(w).color(ui.c.error.text));
            let variables = column![
                ui.sized(strings::environment(), ui.sm())
                    .font(ui.fonts.medium),
                forms::lines(ui, "KEY=VALUE", &self.env_text, Message::Env),
                env_wrong
            ]
            .spacing(6);
            column![
                column![
                    ui.sized(strings::java_field(), ui.sm())
                        .font(ui.fonts.medium),
                    path::with_browse(
                        ui,
                        input::field(
                            ui,
                            "new-java",
                            strings::java_hint(),
                            &form.java,
                            false,
                            Message::Java
                        ),
                        Message::Browse(None)
                    )
                ]
                .spacing(6),
                text(
                    strings::window_size(),
                    "new-window",
                    "1280x720",
                    &form.window,
                    wrong.window,
                    Message::Window
                ),
                text(
                    strings::jvm_args(),
                    "new-jvm",
                    "-XX:+UseZGC",
                    &form.jvm_args,
                    wrong.jvm_args,
                    Message::JvmArgs
                ),
                text(
                    strings::game_args(),
                    "new-game",
                    "--demo",
                    &form.game_args,
                    wrong.game_args,
                    Message::GameArgs
                ),
                text(
                    strings::wrapper(),
                    "new-wrapper",
                    "gamemoderun",
                    &form.wrapper,
                    wrong.wrapper,
                    Message::Wrapper
                ),
                variables,
                crate::gui::widgets::input::switch(
                    ui,
                    strings::betafix(),
                    form.betafix,
                    Message::Betafix
                ),
                folder(
                    strings::start_folder(),
                    "new-spawn",
                    strings::start_hint(),
                    &form.spawn_path,
                    Folder::Spawn
                ),
                folder(
                    strings::versions_folder(),
                    "new-versions",
                    "~/rml/versions",
                    &form.versions,
                    Folder::Versions
                ),
                folder(
                    strings::assets_folder(),
                    "new-assets",
                    "~/rml/assets",
                    &form.assets,
                    Folder::Assets
                ),
                folder(
                    strings::libs_folder(),
                    "new-libs",
                    "~/rml/libs",
                    &form.libs,
                    Folder::Libs
                ),
                folder(
                    strings::accounts_folder(),
                    "new-auth",
                    "~/rml/auth",
                    &form.auth_path,
                    Folder::Accounts
                ),
            ]
            .spacing(16)
        });
        column![forms::settings(ui, rows), advanced, more]
            .spacing(12)
            .into()
    }

    /// What is about to be made, and the command that does the same.
    fn side<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let form = &self.form;
        let name = form.name(&self.taken);
        let icon = self.icons.picture(&env.images, form.icon.as_deref());
        let build = some(&form.build).map_or_else(String::new, |b| format!(" {b}"));
        let about = format!(
            "{} · {}{build}",
            strings::minecraft(&sanitize(&form.version)),
            form.loader_name()
        );
        let installed = self
            .versions
            .iter()
            .any(|v| v.id == form.version && v.installed);
        let note = if installed {
            strings::note_installed()
        } else {
            strings::note_downloads()
        };
        let head = row![
            slot(ui, 72.0, picture(icon, 72.0)),
            column![
                crate::gui::widgets::clamp::clamp(ui, sanitize(&name), 2).font(ui.fonts.bold),
                ui.small(about).color(ui.c.text_muted)
            ]
            .spacing(4)
        ]
        .spacing(12)
        .align_y(Center);
        let card = forms::card(ui, column![head, ui.muted(note)].spacing(12));
        let line = rules::command_line(&form.args(&name));
        column![card, forms::command(ui, line, Message::Copy)]
            .spacing(12)
            .into()
    }
}

#[cfg(test)]
impl InstanceNew {
    pub fn shown_step(&self) -> (Step, String) {
        (self.step, self.form.name(&self.taken))
    }
}
