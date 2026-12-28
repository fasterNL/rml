//! The choices before a launch: everything `rml run` takes, for an instance, an
//! installed version or a game folder. Only what differs from the saved
//! settings becomes an option.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::widget::{column, container, row, text_editor};
use iced::{Center, Fill, Task};
use rmlib::core::run::ServerAddress;
use rmlib::extra::instances::{Instances, LaunchSettings, Loader};
use rmlib::extra::profiles::InstanceConfig;

use super::instance_new::Account as SavedAccount;
use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::games::Spec;
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::pick::{self, Ask};
use crate::gui::route::{InstanceTab, Route, Section};
use crate::gui::rules;
use crate::gui::strings;
use crate::gui::strings::path as paths;
use crate::gui::theme::LG;
use crate::gui::widgets::button::text_button;
use crate::gui::widgets::clamp::clamp;
use crate::gui::widgets::dialog::{self, Confirm, Dialog};
use crate::gui::widgets::feedback::{self, Kind, Toast};
use crate::gui::widgets::forms;
use crate::gui::widgets::input::{self, Segment, segments, select};
use crate::gui::widgets::path;
use crate::gui::widgets::{Element, picture, slot};
use crate::shared::images::Source;
use crate::shared::library::{self, TargetKind};
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error, versions};

const SAVE: &str = "launch-save";

/// Something that can be started.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub kind: TargetKind,
    /// The name of the instance, the id of the version or the folder as shown.
    pub name: String,
    pub dir: PathBuf,
    pub version: Option<String>,
    pub loader: Option<&'static str>,
    /// The folder has its settings in `rml.json`.
    pub saved: bool,
    pub icon: Option<Source>,
}

impl std::fmt::Display for Thing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = sanitize(&self.name);
        match self.kind {
            TargetKind::Instance => f.write_str(&name),
            TargetKind::Version => f.write_str(&strings::installed_version(&name)),
            TargetKind::Directory => f.write_str(&strings::game_folder(&name)),
        }
    }
}

/// The saved settings of what is chosen; they stand in the empty fields.
#[derive(Clone, Debug, Default)]
pub struct Saved {
    pub config: InstanceConfig,
    pub settings: LaunchSettings,
    pub worlds: Vec<String>,
    /// The address of the first server of its list.
    pub server: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Found {
    pub things: Vec<Thing>,
    /// Saved account profiles.
    pub accounts: Vec<SavedAccount>,
}

#[derive(Default)]
pub struct Launch {
    /// Of the route.
    target: String,
    asked: u64,
    loaded: Option<Result<(), String>>,
    things: Vec<Thing>,
    accounts: Vec<SavedAccount>,
    chosen: Option<Thing>,
    saved: Saved,
    pub form: Form,
    advanced: bool,
    tried: bool,
    env_text: text_editor::Content,
    /// The path typed in the dialog that saves a settings file.
    save: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Start {
    #[default]
    Menu,
    World,
    Server,
}

/// A choice between what is saved, on and off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Switch {
    #[default]
    AsSet,
    On,
    Off,
}

impl Switch {
    const ALL: [Self; 3] = [Self::AsSet, Self::On, Self::Off];
}

impl std::fmt::Display for Switch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::AsSet => strings::as_set(),
            Self::On => strings::on(),
            Self::Off => strings::off(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Account {
    #[default]
    AsSet,
    None,
    Profile(SavedAccount),
}

impl std::fmt::Display for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AsSet => f.write_str(strings::as_set()),
            Self::None => f.write_str(strings::no_account()),
            Self::Profile(account) => account.fmt(f),
        }
    }
}

/// The loader to start instead of the saved one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Other(Option<Loader>);

impl std::fmt::Display for Other {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            None => strings::as_set(),
            Some(loader) => strings::loader_name(Some(loader.id())),
        })
    }
}

/// The fields of text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Ram,
    World,
    Server,
    Width,
    Height,
    Java,
    JvmArgs,
    GameArgs,
    Wrapper,
    Build,
    Username,
    Uuid,
    Token,
    Xuid,
    Accounts,
    GamePath,
    SpawnPath,
    Versions,
    Assets,
    Libs,
    Jar,
    VersionJson,
    LogFile,
    From,
    /// The version a game folder runs.
    Version,
}

#[derive(Clone, Debug, Default)]
pub struct Form {
    pub offline: bool,
    pub account: Account,
    pub start: Start,
    pub loader: Option<Loader>,
    pub betafix: Switch,
    pub ely: Switch,
    pub env: String,
    text: std::collections::HashMap<Field, String>,
}

impl std::hash::Hash for Field {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (*self as u8).hash(state);
    }
}

impl Form {
    pub fn get(&self, field: Field) -> &str {
        self.text.get(&field).map_or("", String::as_str)
    }

    pub fn set(&mut self, field: Field, text: String) {
        self.text.insert(field, text);
    }

    fn some(&self, field: Field) -> Option<&str> {
        Some(self.get(field).trim()).filter(|t| !t.is_empty())
    }
}

/// Why nothing is started, and the field it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong(pub Option<Field>, pub String);

/// The options of `rml run` for these choices.
pub fn args(thing: &Thing, form: &Form, output: Option<&str>) -> Result<Vec<String>, Wrong> {
    let wrong = |field, text: &str| Err(Wrong(Some(field), text.to_string()));
    let mut args = vec!["run".to_string()];
    let path = |text: &str| musutils::fs::expand(text).display().to_string();
    let instance = thing.kind == TargetKind::Instance;
    let from = form.some(Field::From).map(path);
    if instance {
        for field in [Field::From, Field::GamePath] {
            if form.some(field).is_some() {
                return wrong(field, strings::not_for_instances());
            }
        }
    }
    match thing.kind {
        // Saving reads the settings of the folder of the instance
        TargetKind::Instance if output.is_some() => {
            args.push(format!("--instance={}", thing.dir.display()));
        }
        TargetKind::Instance => args.push(format!("--instance-name={}", thing.name)),
        TargetKind::Directory => match &from {
            Some(_) => args.push(format!("--game-path={}", thing.dir.display())),
            None if thing.saved => args.push(format!("--instance={}", thing.dir.display())),
            None => args.push(format!("--game-path={}", thing.dir.display())),
        },
        TargetKind::Version => {}
    }
    if let Some(from) = from {
        let flag = if Path::new(&from).is_dir() {
            "instance"
        } else {
            "instance-file"
        };
        args.push(format!("--{flag}={from}"));
    }
    if form.offline && instance && output.is_none() {
        args.push("--offline".into());
    }
    match &form.account {
        Account::AsSet => {}
        Account::None => args.push("--no-profile".into()),
        Account::Profile(account) => args.push(format!("--profile={}", account.name)),
    }
    if let Some(ram) = form.some(Field::Ram) {
        match rules::memory(ram) {
            Some(ram) => args.push(format!("--ram={ram}")),
            None => return wrong(Field::Ram, strings::memory_wrong()),
        }
    }
    match form.start {
        Start::Menu => {}
        Start::World => match form.some(Field::World) {
            Some(world) => args.push(format!("--world={world}")),
            None => return wrong(Field::World, strings::world_none()),
        },
        Start::Server => match form.some(Field::Server) {
            Some(server) if server.parse::<ServerAddress>().is_ok() => {
                args.push(format!("--server={server}"));
            }
            _ => return wrong(Field::Server, strings::server_wrong()),
        },
    }
    match (form.some(Field::Width), form.some(Field::Height)) {
        (None, None) => {}
        (width, height) => {
            let side = |text: Option<&str>| text?.parse::<u32>().ok().filter(|n| *n > 0);
            match (side(width), side(height)) {
                (Some(width), Some(height)) => {
                    args.push(format!("--width={width}"));
                    args.push(format!("--height={height}"));
                }
                _ => return wrong(Field::Width, strings::sides_wrong()),
            }
        }
    }
    for (field, flag) in [(Field::JvmArgs, "jvm-args"), (Field::GameArgs, "game-args")] {
        if let Some(text) = form.some(field) {
            if let Some(e) = rules::args_error(text) {
                return Err(Wrong(Some(field), e));
            }
            args.push(format!("--{flag}={text}"));
        }
    }
    if let Some(wrapper) = form.some(Field::Wrapper) {
        if let Some(e) = rules::args_error(wrapper) {
            return Err(Wrong(Some(Field::Wrapper), e));
        }
        args.push(format!("--wrapper={wrapper}"));
    }
    for (name, value) in rules::env_lines(&form.env).map_err(|e| Wrong(None, e))? {
        args.push(format!("--env={name}={value}"));
    }
    if let Some(loader) = form.loader {
        match form.some(Field::Build) {
            Some(build) => args.push(format!("--{}={build}", loader.id())),
            None => return wrong(Field::Build, strings::build_none()),
        }
    }
    match form.betafix {
        Switch::AsSet => {}
        Switch::On => args.push("--betafix".into()),
        Switch::Off => args.push("--no-betafix".into()),
    }
    match form.ely {
        Switch::AsSet => {}
        Switch::On => args.push("--ely".into()),
        Switch::Off => args.push("--no-ely".into()),
    }
    let loader = form.loader.map(|loader| loader.id()).or(thing.loader);
    if loader == Some("neoforge") && form.some(Field::Jar).is_some() {
        return wrong(Field::Jar, strings::jar_neoforge());
    }
    let version = thing.version.as_deref().or(form.some(Field::Version));
    // Forge before 1.13 changes the given jar itself
    let own = version
        .filter(|_| form.some(Field::From).is_none())
        .is_some_and(|v| versions::numbers(v).0 >= vec![1, 13]);
    if loader == Some("forge") && own && form.some(Field::Jar).is_some() {
        return wrong(Field::Jar, strings::jar_forge());
    }
    for (field, flag) in [
        (Field::Username, "username"),
        (Field::Uuid, "uuid"),
        (Field::Token, "token"),
        (Field::Xuid, "xuid"),
    ] {
        args.extend(form.some(field).map(|v| format!("--{flag}={v}")));
    }
    if let Some(java) = form.some(Field::Java) {
        let java = crate::cli::commands::instance::java_setting(java.into());
        args.push(format!("--java={}", java.display()));
    }
    for (field, flag) in [
        (Field::Accounts, "auth-path"),
        (Field::GamePath, "game-path"),
        (Field::SpawnPath, "spawn-path"),
        (Field::Versions, "versions"),
        (Field::Assets, "assets"),
        (Field::Libs, "libs"),
        (Field::Jar, "jar"),
        (Field::VersionJson, "version-json"),
        (Field::LogFile, "log-file"),
    ] {
        args.extend(form.some(field).map(|v| format!("--{flag}={}", path(v))));
    }
    if let Some(output) = output {
        args.push(format!("--instance-output={}", path(output)));
    }
    let version = match thing.kind {
        TargetKind::Version => Some(thing.name.clone()),
        TargetKind::Directory if !thing.saved && form.some(Field::From).is_none() => {
            match form.some(Field::Version) {
                Some(version) => Some(version.to_string()),
                None => return wrong(Field::Version, strings::version_none()),
            }
        }
        _ => None,
    };
    if let Some(version) = version {
        args.push("--".into());
        args.push(version);
    }
    Ok(args)
}

#[derive(Clone, Debug)]
pub enum Message {
    Loaded(u64, Outcome<Arc<Found>>),
    Read(u64, Outcome<Arc<Saved>>),
    Reload,
    Choose(Thing),
    Offline(bool),
    Account(Account),
    Start(Start),
    Loader(Option<Loader>),
    Betafix(Switch),
    Ely(Switch),
    Text(Field, String),
    Env(text_editor::Action),
    Advanced,
    Play,
    /// Print the command of the launch instead.
    Just,
    AskSave,
    SavePath(String),
    BrowseSave,
    PickedSave(crate::gui::pick::Picked),
    Browse(Field),
    Picked(Field, crate::gui::pick::Picked),
    Save,
    /// The file is there, and the user said to replace it.
    Overwrite(String),
    CloseSave,
    Copy,
    Go(Route),
}

fn find(env: &Env, asked: u64) -> Task<Message> {
    let instances = env.instances();
    let tested = env.fixed.is_some();
    Task::future(async move {
        let work = move || -> Outcome<Arc<Found>> {
            let rows = library::rows(&instances()?, Vec::new(), tested)?;
            let things = rows.into_iter().filter(|r| !r.broken).map(|row| Thing {
                kind: row.target.kind,
                name: row.target.name,
                dir: row.target.dir,
                version: row.target.version,
                loader: row.target.loader,
                saved: row.target.saved,
                icon: row.icon,
            });
            let mut found = Found {
                things: things.collect(),
                accounts: Vec::new(),
            };
            if !tested {
                use rmlib::extra::profiles::{ProfileKind, list_profiles};
                for kind in [ProfileKind::Ms, ProfileKind::Ely] {
                    let ely = kind == ProfileKind::Ely;
                    let names = list_profiles(kind).map_err(error)?.into_iter();
                    found
                        .accounts
                        .extend(names.map(|name| SavedAccount { name, ely }));
                }
            }
            Ok(Arc::new(found))
        };
        let done = tokio::task::spawn_blocking(work).await;
        let done = done.unwrap_or_else(|_| Err(strings::internal_error().into()));
        Message::Loaded(asked, done.map_err(|e| clean(&e)))
    })
}

/// The saved settings of `thing`.
fn read(instances: &Instances, thing: &Thing) -> Outcome<Saved> {
    let mut saved = Saved::default();
    if thing.kind == TargetKind::Instance {
        saved.config = instances.get(&thing.name).map_err(error)?.config;
        saved.settings = instances.launch_settings(&thing.name).map_err(error)?;
    } else if thing.kind == TargetKind::Directory && thing.saved {
        let file = rmlib::extra::profiles::instance_default_path(&thing.dir);
        saved.config = rmlib::extra::profiles::load_instance(&file).map_err(error)?;
        saved.settings = rmlib::extra::instances::load_launch_settings(&file).map_err(error)?;
    }
    if thing.kind != TargetKind::Version {
        let saves = std::fs::read_dir(thing.dir.join("saves"));
        for entry in saves.into_iter().flatten().flatten() {
            if entry.path().join("level.dat").is_file() {
                saved.worlds.extend(entry.file_name().into_string().ok());
            }
        }
        saved.worlds.sort();
        #[cfg(feature = "resman-servers")]
        {
            let servers = rmlib::extra::resman::servers::Servers::at(&thing.dir).list();
            saved.server = servers
                .ok()
                .and_then(|s| s.into_iter().find(|s| !s.hidden))
                .map(|s| s.address);
        }
    }
    Ok(saved)
}

fn key_of(thing: &Thing) -> String {
    match thing.kind {
        TargetKind::Instance => Spec::instance_key(&thing.name),
        TargetKind::Version => Spec::version_key(&thing.name),
        TargetKind::Directory => format!("folder {}", thing.dir.display()),
    }
}

impl Launch {
    fn choose(&mut self, thing: Thing, env: &Env) -> Effect<Message> {
        self.asked += 1;
        self.form = Form::default();
        self.env_text = text_editor::Content::new();
        self.saved = Saved::default();
        self.tried = false;
        let (asked, instances, of) = (self.asked, env.instances(), thing.clone());
        let icon = thing.icon.clone().map(Do::Image);
        self.chosen = Some(thing);
        let mut effect = Effect::from(Do::Run(Task::future(async move {
            let work = move || read(&instances()?, &of);
            let done = tokio::task::spawn_blocking(work).await;
            let done = done.unwrap_or_else(|_| Err(strings::internal_error().into()));
            Message::Read(asked, done.map(Arc::new).map_err(|e| clean(&e)))
        })));
        effect.0.extend(icon);
        effect
    }

    /// What the route asks for: a folder by its path, `version:ID`, or a name.
    fn wanted(&self) -> Option<Thing> {
        let target = self.target.as_str();
        let of = |kind: TargetKind, name: &str| {
            let found = self.things.iter().find(|t| {
                t.kind == kind
                    && match kind {
                        TargetKind::Directory => t.dir == Path::new(name),
                        _ => t.name == name,
                    }
            });
            found.cloned()
        };
        match target.strip_prefix("version:") {
            Some(id) => of(TargetKind::Version, id),
            None => of(TargetKind::Instance, target)
                .or_else(|| of(TargetKind::Directory, target))
                .or_else(|| of(TargetKind::Version, target)),
        }
    }

    fn spec(&self, thing: &Thing, args: Vec<String>) -> Spec {
        let version = thing.version.as_deref().map(sanitize).unwrap_or_default();
        let about = match thing.kind {
            TargetKind::Instance => {
                format!("{version} · {}", strings::loader_name(thing.loader))
            }
            _ => String::new(),
        };
        // Installed and checked first, unless the choices change what that would be
        let plain = !self.form.offline
            && self.form.loader.is_none()
            && self.form.account == Account::AsSet
            && thing.kind == TargetKind::Instance;
        let prepare = plain.then(|| thing.name.clone());
        let title = match thing.kind {
            TargetKind::Version => strings::minecraft(&sanitize(&thing.name)),
            _ => sanitize(&thing.name),
        };
        Spec::custom(key_of(thing), title, about, prepare, args)
    }

    /// Starts `rml run`, with `--just-command` or a settings file to write.
    fn start(&mut self, env: &Env, output: Option<&str>, just: bool) -> Effect<Message> {
        let Some(thing) = self.chosen.clone() else {
            return Effect::none();
        };
        if output.is_none() && !just && env.games.is_active(&key_of(&thing)) {
            return Do::Go(Route::Game(key_of(&thing))).into();
        }
        match args(&thing, &self.form, output) {
            Ok(mut args) => {
                let spec = if output.is_some() || just {
                    let at = args.iter().position(|a| a == "--");
                    if just {
                        args.insert(at.unwrap_or(args.len()), "--just-command".into());
                    }
                    let title = if just {
                        strings::just_title()
                    } else {
                        strings::save_title()
                    };
                    let title = format!("{title}: {}", sanitize(&thing.name));
                    let key = format!("command {}", key_of(&thing));
                    Spec::custom(key, title, String::new(), None, args)
                } else {
                    self.spec(&thing, args)
                };
                Do::Play(spec).into()
            }
            Err(Wrong(field, text)) => {
                self.tried = true;
                if !matches!(
                    field,
                    Some(Field::World | Field::Server | Field::Width | Field::Version)
                ) {
                    self.advanced = true;
                }
                Effect::toast(Kind::Error, text)
            }
        }
    }
}

impl Page for Launch {
    type Message = Message;

    fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
        if let Route::Launch(target) = route {
            if *target != self.target {
                self.chosen = None;
                self.loaded = None;
            }
            self.target = target.clone();
        }
        self.save = None;
        self.asked += 1;
        Do::Run(find(env, self.asked)).into()
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Loaded(asked, _) if asked != self.asked => {}
            Message::Loaded(_, Err(e)) => self.loaded = Some(Err(e)),
            Message::Loaded(_, Ok(found)) => {
                self.things = found.things.clone();
                self.accounts = found.accounts.clone();
                self.loaded = Some(Ok(()));
                // What was chosen and typed stays, as long as it is there
                let kept = self.chosen.as_ref().filter(|c| self.things.contains(c));
                if kept.is_none() {
                    let first = self.wanted().or_else(|| self.things.first().cloned());
                    self.chosen = None;
                    if let Some(first) = first {
                        return self.choose(first, env);
                    }
                }
            }
            Message::Read(asked, _) if asked != self.asked => {}
            Message::Read(_, Ok(saved)) => {
                self.saved = Arc::unwrap_or_clone(saved);
                if let Some(world) = self.saved.worlds.first() {
                    self.form.set(Field::World, world.clone());
                }
                if let Some(server) = &self.saved.server {
                    self.form.set(Field::Server, server.clone());
                }
            }
            Message::Read(_, Err(e)) => return Effect::toast(Kind::Warning, e),
            Message::Reload => {
                self.loaded = None;
                self.asked += 1;
                return Do::Run(find(env, self.asked)).into();
            }
            Message::Choose(thing) => return self.choose(thing, env),
            Message::Offline(on) => self.form.offline = on,
            Message::Account(account) => {
                // Another account may have the same name
                if let Account::Profile(account) = &account {
                    self.form.ely = match account.ely {
                        true => Switch::On,
                        false => Switch::Off,
                    };
                } else if matches!(self.form.account, Account::Profile(_)) {
                    self.form.ely = Switch::AsSet;
                }
                self.form.account = account;
            }
            Message::Start(start) => self.form.start = start,
            Message::Loader(loader) => self.form.loader = loader,
            Message::Betafix(on) => self.form.betafix = on,
            Message::Ely(on) => self.form.ely = on,
            Message::Text(field, text) => self.form.set(field, text),
            Message::Env(action) => {
                self.env_text.perform(action);
                self.form.env = self.env_text.text();
            }
            Message::Advanced => self.advanced = !self.advanced,
            Message::Play => return self.start(env, None, false),
            Message::Just => return self.start(env, None, true),
            Message::AskSave => {
                let dir = self.chosen.as_ref().map(|t| t.dir.join("launch.json"));
                let path = dir.map(|d| library::short(&d)).unwrap_or_default();
                self.save = Some(path);
                return Do::Run(iced::widget::operation::focus(iced::widget::Id::new(SAVE))).into();
            }
            Message::SavePath(path) => self.save = Some(path),
            Message::BrowseSave => {
                let typed = self.save.clone().unwrap_or_default();
                let ask = Ask::save(strings::save_settings(), "launch.json")
                    .filter((paths::json(), &["json"]))
                    .from(&typed);
                return pick::ask(env, ask, Message::PickedSave);
            }
            Message::PickedSave(picked) => {
                return pick::then(picked, |path| self.update(Message::SavePath(path), env));
            }
            Message::Browse(field) => {
                if let Some(ask) = picker(field) {
                    let ask = ask.from(self.form.get(field));
                    return pick::ask(env, ask, move |picked| Message::Picked(field, picked));
                }
            }
            Message::Picked(field, picked) => {
                return pick::then(picked, |path| self.update(Message::Text(field, path), env));
            }
            Message::Save => {
                let path = self.save.clone().unwrap_or_default();
                if path.trim().is_empty() {
                    return Effect::none();
                }
                self.save = None;
                let path = path.trim().to_string();
                if musutils::fs::expand(&path).exists() {
                    return Do::Confirm(Confirm {
                        title: strings::replace_file(&sanitize(&path)),
                        text: strings::replace_text().into(),
                        button: strings::replace(),
                        danger: true,
                        word: None,
                        yes: Message::Overwrite(path),
                    })
                    .into();
                }
                return self.start(env, Some(&path), false);
            }
            Message::Overwrite(path) => return self.start(env, Some(&path), false),
            Message::CloseSave => self.save = None,
            Message::Copy => {
                let Some(line) = self.line() else {
                    return Effect::none();
                };
                return Effect::from(Do::Run(iced::clipboard::write(line)))
                    .and(Do::Toast(Toast::new(Kind::Success, strings::copied())));
            }
            Message::Go(route) => return Do::Go(route).into(),
        }
        Effect::none()
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let mut crumbs = vec![(
            Section::Library.title().to_string(),
            Route::Section(Section::Library),
        )];
        let Some(thing) = &self.chosen else {
            return Header {
                crumbs,
                ..Header::new(strings::launch())
            };
        };
        if thing.kind == TargetKind::Instance {
            let tab = InstanceTab::Overview;
            let name = thing.name.clone();
            crumbs.push((sanitize(&name), Route::Instance { name, tab }));
        }
        let version = thing.version.as_deref().map(sanitize);
        let subtitle = version.map_or_else(String::new, |v| {
            format!(
                "{} · {}",
                strings::minecraft(&v),
                strings::loader_name(thing.loader)
            )
        });
        let icon = thing.icon.as_ref().and_then(|i| env.images.get(i));
        let icon = icon.unwrap_or_else(|| block("grass"));
        Header {
            crumbs,
            subtitle,
            lead: Some(slot(ui, 72.0, picture(icon, 72.0))),
            ..Header::new(if thing.kind == TargetKind::Instance {
                strings::launch().to_string()
            } else {
                sanitize(&thing.name)
            })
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
                return feedback::failed(ui, strings::library_failed(), e, vec![again.into()]);
            }
            Some(Ok(())) => {}
        }
        let Some(thing) = &self.chosen else {
            let new = text_button(ui, strings::new_instance())
                .primary()
                .on_press(Message::Go(Route::InstanceNew));
            return feedback::empty(
                ui,
                block("grass"),
                strings::nothing_to_play(),
                strings::nothing_to_play_text(),
                vec![new.into()],
            );
        };
        forms::split(ui, self.main(env, thing), self.side(env, thing))
    }

    fn dialog<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        let ui = &env.ui;
        let path = self.save.as_ref()?;
        let field = || {
            input::field(ui, SAVE, "launch.json", path, false, Message::SavePath)
                .font(ui.fonts.mono)
                .on_submit(Message::Save)
        };
        let mut dialog = dialog::form(
            ui,
            strings::save_settings(),
            (strings::settings_file(), field()),
            strings::save_help(),
            None,
            (strings::save(), Message::Save),
            Message::CloseSave,
        );
        dialog.body = input::labelled(
            ui,
            strings::settings_file(),
            path::with_browse(ui, field(), Message::BrowseSave),
            Some(strings::save_help()),
            None,
        );
        Some(dialog)
    }
}

impl Launch {
    fn line(&self) -> Option<String> {
        let thing = self.chosen.as_ref()?;
        args(thing, &self.form, None)
            .ok()
            .map(|a| rules::command_line(&a))
    }

    /// The error of a field, once a launch was tried.
    fn wrong(&self, thing: &Thing, field: Field) -> Option<String> {
        if !self.tried {
            return None;
        }
        match args(thing, &self.form, None) {
            Err(Wrong(at, text)) if at == Some(field) => Some(text),
            _ => None,
        }
    }

    fn input<'a>(
        &'a self,
        env: &'a Env,
        field: Field,
        id: &'static str,
        hint: &str,
        wrong: bool,
    ) -> iced::widget::TextInput<'a, Message> {
        let value = self.form.get(field);
        input::field(&env.ui, id, hint, value, wrong, move |t| {
            Message::Text(field, t)
        })
    }

    fn labelled<'a>(
        &'a self,
        env: &'a Env,
        thing: &Thing,
        label: &'static str,
        field: Field,
        id: &'static str,
        hint: &str,
    ) -> Element<'a, Message> {
        let ui = &env.ui;
        let wrong = self.wrong(thing, field);
        let mut input = self.input(env, field, id, hint, wrong.is_some());
        if field == Field::Token {
            input = input.secure(true);
        }
        let wrong = wrong.map(|w| ui.small(w).color(ui.c.error.text));
        let input: Element<'a, Message> = match picker(field) {
            Some(_) => path::with_browse(ui, input, Message::Browse(field)),
            None => input.into(),
        };
        column![ui.sized(label, ui.sm()).font(ui.fonts.medium), input, wrong]
            .spacing(6)
            .into()
    }

    fn main<'a>(&'a self, env: &'a Env, thing: &'a Thing) -> Element<'a, Message> {
        let ui = &env.ui;
        let form = &self.form;
        let config = &self.saved.config;
        let what = column![
            ui.sized(strings::what(), ui.sm()).font(ui.fonts.medium),
            select(
                ui,
                self.things.clone(),
                Some(thing.clone()),
                Message::Choose
            )
        ]
        .spacing(6);
        let mut rows = Vec::new();
        if thing.kind == TargetKind::Directory && !thing.saved {
            let wrong = self.wrong(thing, Field::Version);
            let field = self.input(
                env,
                Field::Version,
                "launch-version",
                "1.21.1",
                wrong.is_some(),
            );
            rows.push(forms::setting(
                ui,
                strings::step_version(),
                strings::folder_version(),
                field,
                wrong,
            ));
        }
        if thing.kind == TargetKind::Instance {
            rows.push(forms::setting(
                ui,
                strings::play_offline(),
                strings::offline_about(),
                crate::gui::widgets::input::switch(
                    ui,
                    strings::on(),
                    form.offline,
                    Message::Offline,
                ),
                None,
            ));
        }
        let accounts: Vec<Account> = [Account::AsSet, Account::None]
            .into_iter()
            .chain(self.accounts.iter().cloned().map(Account::Profile))
            .collect();
        let saved_account = match (&config.profile, &config.username) {
            (_, Some(name)) => strings::saved_as(&sanitize(name)),
            _ => strings::account_refreshed().into(),
        };
        rows.push(forms::setting(
            ui,
            strings::account(),
            saved_account,
            select(ui, accounts, Some(form.account.clone()), Message::Account),
            None,
        ));
        let saved_ram = config.ram.as_deref().map(sanitize);
        let wrong = self.wrong(thing, Field::Ram);
        let hint = saved_ram.unwrap_or_else(|| "4G".into());
        let ram = self.input(env, Field::Ram, "launch-ram", &hint, wrong.is_some());
        rows.push(forms::setting(
            ui,
            strings::memory(),
            strings::for_this_launch(),
            container(ram).width(120),
            wrong,
        ));
        let starts = [
            (Start::Menu, Segment::Word(strings::start_menu())),
            (Start::World, Segment::Word(strings::start_world())),
            (Start::Server, Segment::Word(strings::start_server())),
        ];
        let start = segments(ui, starts, form.start, Message::Start);
        let start_field: Option<Element<'a, Message>> = match form.start {
            Start::Menu => None,
            Start::World if !self.saved.worlds.is_empty() => {
                let chosen = Some(form.get(Field::World).to_string());
                Some(select(ui, self.saved.worlds.clone(), chosen, |w| {
                    Message::Text(Field::World, w)
                }))
            }
            Start::World => Some(
                self.input(
                    env,
                    Field::World,
                    "launch-world",
                    strings::world_hint(),
                    false,
                )
                .into(),
            ),
            Start::Server => Some(
                self.input(
                    env,
                    Field::Server,
                    "launch-server",
                    strings::host_hint(),
                    false,
                )
                .into(),
            ),
        };
        let wrong = self
            .wrong(thing, Field::World)
            .or_else(|| self.wrong(thing, Field::Server));
        rows.push(forms::setting(
            ui,
            strings::start_in(),
            strings::start_in_about(),
            column![start, start_field].spacing(8),
            wrong,
        ));
        let window = self.saved.settings.window;
        let width = window.map_or_else(|| strings::width().into(), |w| w.width.to_string());
        let height = window.map_or_else(|| strings::height().into(), |w| w.height.to_string());
        let wrong = self.wrong(thing, Field::Width);
        let sides = row![
            self.input(env, Field::Width, "launch-width", &width, wrong.is_some()),
            ui.muted("×"),
            self.input(
                env,
                Field::Height,
                "launch-height",
                &height,
                wrong.is_some()
            ),
        ]
        .spacing(8)
        .align_y(Center);
        rows.push(forms::setting(
            ui,
            strings::window_size(),
            strings::width_and_height(),
            sides,
            wrong,
        ));
        let advanced = text_button(ui, strings::advanced())
            .icon(if self.advanced {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            })
            .ghost()
            .on_press(Message::Advanced);
        let more = self.advanced.then(|| self.more(env, thing));
        column![what, forms::settings(ui, rows), advanced, more]
            .spacing(16)
            .into()
    }

    fn more<'a>(&'a self, env: &'a Env, thing: &'a Thing) -> Element<'a, Message> {
        let ui = &env.ui;
        let config = &self.saved.config;
        let settings = &self.saved.settings;
        let text = |value: &Option<String>, other: &str| {
            value.as_deref().map_or_else(|| other.to_string(), sanitize)
        };
        let java = config.java.as_ref().map(|j| j.display().to_string());
        let heading = |name| ui.heading(name, LG).color(ui.c.title);
        let field =
            |label, field, id, hint: &str| self.labelled(env, thing, label, field, id, hint);
        let choice = |label: &'static str, chosen, message: fn(Switch) -> Message| {
            column![
                ui.sized(label, ui.sm()).font(ui.fonts.medium),
                select(ui, Switch::ALL.to_vec(), Some(chosen), message)
            ]
            .spacing(6)
        };
        let loaders: Vec<Other> = std::iter::once(None)
            .chain(Loader::ALL.into_iter().map(Some))
            .map(Other)
            .collect();
        let loader = column![
            ui.sized(strings::mod_loader(), ui.sm())
                .font(ui.fonts.medium),
            select(ui, loaders, Some(Other(self.form.loader)), |o: Other| {
                Message::Loader(o.0)
            })
        ]
        .spacing(6);
        let build = self.form.loader.map(|_| {
            field(
                strings::loader_version(),
                Field::Build,
                "launch-build",
                "0.16.9",
            )
        });
        let variables = column![
            ui.sized(strings::environment(), ui.sm())
                .font(ui.fonts.medium),
            forms::lines(ui, "KEY=VALUE", &self.env_text, Message::Env)
        ]
        .spacing(6);
        column![
            heading(strings::java_and_args()),
            field(
                strings::java_field(),
                Field::Java,
                "launch-java",
                &text(&java, strings::java_hint())
            ),
            field(
                strings::jvm_args(),
                Field::JvmArgs,
                "launch-jvm",
                &text(&config.jvm_args, "")
            ),
            field(
                strings::game_args(),
                Field::GameArgs,
                "launch-game",
                &text(&config.game_args, "")
            ),
            field(
                strings::wrapper(),
                Field::Wrapper,
                "launch-wrapper",
                &text(&settings.wrapper, "")
            ),
            variables,
            heading(strings::loader_and_fixes()),
            loader,
            build,
            choice(strings::betafix(), self.form.betafix, Message::Betafix),
            heading(strings::account_by_hand()),
            field(
                strings::nickname_word(),
                Field::Username,
                "launch-nick",
                &text(&config.username, strings::from_account())
            ),
            choice(strings::ely(), self.form.ely, Message::Ely),
            field("UUID", Field::Uuid, "launch-uuid", ""),
            field(strings::token(), Field::Token, "launch-token", ""),
            field(strings::xuid(), Field::Xuid, "launch-xuid", ""),
            field(
                strings::accounts_folder(),
                Field::Accounts,
                "launch-auth",
                "~/rml/auth"
            ),
            heading(strings::folders_and_files()),
            field(
                strings::game_folder_word(),
                Field::GamePath,
                "launch-gamepath",
                strings::game_folder_hint()
            ),
            field(
                strings::start_folder(),
                Field::SpawnPath,
                "launch-spawn",
                strings::start_folder_hint()
            ),
            field(
                strings::versions_folder(),
                Field::Versions,
                "launch-versions",
                "~/rml/versions"
            ),
            field(
                strings::assets_folder(),
                Field::Assets,
                "launch-assets",
                "~/rml/assets"
            ),
            field(
                strings::libs_folder(),
                Field::Libs,
                "launch-libs",
                "~/rml/libs"
            ),
            field(strings::client_jar(), Field::Jar, "launch-jar", ""),
            field(
                strings::version_json(),
                Field::VersionJson,
                "launch-json",
                ""
            ),
            field(
                strings::log_file(),
                Field::LogFile,
                "launch-log",
                "logs/rml-latest.log"
            ),
            field(
                strings::load_from(),
                Field::From,
                "launch-from",
                "~/games/pack/rml.json"
            ),
        ]
        .spacing(12)
        .into()
    }

    /// What is started, the buttons and the command.
    fn side<'a>(&'a self, env: &'a Env, thing: &'a Thing) -> Element<'a, Message> {
        let ui = &env.ui;
        let version = thing.version.as_deref().map(sanitize);
        let about = match thing.kind {
            TargetKind::Instance => format!(
                "{} · {}",
                strings::minecraft(&version.unwrap_or_default()),
                strings::loader_name(thing.loader)
            ),
            TargetKind::Version => strings::without_instance().into(),
            TargetKind::Directory => library::short(&thing.dir),
        };
        let running = env.games.is_active(&key_of(thing));
        let play = text_button(
            ui,
            if running {
                strings::show_game()
            } else {
                strings::play()
            },
        )
        .icon(Icon::Play)
        .primary()
        .on_press(Message::Play);
        let save = text_button(ui, strings::save_settings())
            .small()
            .on_press(Message::AskSave);
        let just = text_button(ui, strings::just_command())
            .small()
            .on_press(Message::Just);
        let card = forms::card(
            ui,
            column![
                clamp(ui, sanitize(&thing.name), 2)
                    .size(LG)
                    .font(ui.fonts.bold),
                ui.muted(about),
                container(play).width(Fill).padding([8, 0]),
                row![save, just].spacing(8).wrap()
            ]
            .spacing(6),
        );
        let line = self.line().unwrap_or_else(|| strings::line_wrong().into());
        column![card, forms::command(ui, line, Message::Copy)]
            .spacing(12)
            .into()
    }
}

/// The picker of the fields that hold a path.
fn picker(field: Field) -> Option<Ask> {
    let json = (paths::json(), &["json"][..]);
    Some(match field {
        Field::Java => Ask::file(strings::java_field()),
        Field::Accounts => Ask::folder(strings::accounts_folder()),
        Field::GamePath => Ask::folder(strings::game_folder_word()),
        Field::SpawnPath => Ask::folder(strings::start_folder()),
        Field::Versions => Ask::folder(strings::versions_folder()),
        Field::Assets => Ask::folder(strings::assets_folder()),
        Field::Libs => Ask::folder(strings::libs_folder()),
        Field::Jar => Ask::file(strings::client_jar()),
        Field::VersionJson => Ask::file(strings::version_json()).filter(json),
        Field::LogFile => Ask::save(strings::log_file(), "rml-latest.log"),
        Field::From => Ask::file(strings::load_from()).filter(json),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(kind: TargetKind, name: &str) -> Thing {
        Thing {
            kind,
            name: name.into(),
            dir: Path::new("/games").join(name),
            version: None,
            loader: None,
            saved: false,
            icon: None,
        }
    }

    #[test]
    fn only_what_was_chosen_becomes_an_option() {
        let mut form = Form::default();
        let instance = thing(TargetKind::Instance, "Fun");
        assert_eq!(
            args(&instance, &form, None).unwrap(),
            ["run", "--instance-name=Fun"]
        );
        form.offline = true;
        form.set(Field::Ram, "6".into());
        form.start = Start::Server;
        form.set(Field::Server, "localhost:25565".into());
        form.set(Field::Width, "800".into());
        assert_eq!(
            args(&instance, &form, None).unwrap_err().0,
            Some(Field::Width)
        );
        form.set(Field::Height, "600".into());
        assert_eq!(
            args(&instance, &form, None).unwrap()[2..],
            [
                "--offline",
                "--ram=6G",
                "--server=localhost:25565",
                "--width=800",
                "--height=600"
            ]
        );
        let version = thing(TargetKind::Version, "1.21.1");
        assert_eq!(
            args(&version, &Form::default(), None).unwrap(),
            ["run", "--", "1.21.1"]
        );
        let folder = thing(TargetKind::Directory, "old");
        let error = args(&folder, &Form::default(), None).unwrap_err();
        assert_eq!(error.0, Some(Field::Version));
        // Paths are written as the system does
        let output = std::env::temp_dir().join("a.json");
        let output = output.to_str().unwrap();
        let saved = args(&instance, &Form::default(), Some(output)).unwrap();
        let from = format!("--instance={}", instance.dir.display());
        let to = format!("--instance-output={output}");
        assert_eq!(saved, ["run", from.as_str(), to.as_str()]);
    }
}
