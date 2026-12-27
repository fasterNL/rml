//! A new server: from a version and core, from an .mrpack, or with a jar of the
//! user's own.

use std::path::PathBuf;

use iced::widget::{column, container, row, text_editor};
use iced::{Fill, Task};
use rmlib::extra::server::{
    Address, CoreBuild, CoreChoice, EULA_URL, Properties, ServerConfig, ServerCore, Servers,
    core_builds, guess_version,
};

use super::settings::CoreName;
use super::{note, report, servers};
use crate::cli::commands::server::settings::{Difficulty, GameMode, SettingsArgs};
use crate::gui::effect::{Do, Effect};
use crate::gui::icons::Icon;
use crate::gui::pages::{Env, Header, Page};
use crate::gui::pick::{self, Ask};
use crate::gui::route::{Route, Section};
use crate::gui::strings::hosting as words;
use crate::gui::strings::path as paths;
use crate::gui::tasks::{Changed, Job, Progress};
use crate::gui::widgets::Element;
use crate::gui::widgets::button::text_button;
use crate::gui::widgets::data::section;
use crate::gui::widgets::feedback::Kind;
use crate::gui::widgets::icon_grid::{Icons, ensure, icon_grid};
use crate::gui::widgets::input::{self, Segment, check, labelled, segments, select, switch};
use crate::gui::widgets::path;
use crate::shared::text::sanitize;
use crate::shared::{Outcome, error};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Want {
    #[default]
    Plain,
    Mods,
    Plugins,
    Pack,
    /// A jar of the user's own.
    Own,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Who {
    #[default]
    Local,
    Every,
    One,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Version,
    Pack,
    Jar,
    Name,
    Address,
    Port,
    Ram,
    MaxPlayers,
    Seed,
    Motd,
    Keep,
    Java,
    Jvm,
}

#[derive(Clone, Debug)]
pub enum Message {
    Want(Want),
    Core(ServerCore),
    Text(Field, String),
    Browse(Field),
    Picked(Field, crate::gui::pick::Picked),
    /// A version of the list.
    Version(String),
    Versions(Outcome<Vec<Listed>>),
    /// The version the jar of this path seems to be of.
    Guessed(String, Option<String>),
    Build(String),
    Builds(u64, Outcome<Vec<CoreBuild>>),
    Icon(Option<String>),
    Icons(Icons),
    Who(Who),
    GameMode(Mode),
    Difficulty(Level),
    WhiteList(bool),
    Accounts(bool),
    AutoRestart(bool),
    Advanced,
    Other(text_editor::Action),
    Eula(bool),
    CopyEula,
    Create,
}

/// A version of Mojang.
#[derive(Clone, Debug)]
pub struct Listed {
    id: String,
    release: bool,
}

macro_rules! named {
    ($name:ident($type:ident)) => {
        #[derive(Clone, Copy, Debug)]
        pub struct $name($type);

        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool {
                std::mem::discriminant(&self.0) == std::mem::discriminant(&other.0)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Debug::fmt(&self.0, f)
            }
        }
    };
}
named!(Mode(GameMode));
named!(Level(Difficulty));

/// What is typed and chosen.
#[derive(Default)]
struct Form {
    want: Want,
    core: ServerCore,
    text: std::collections::BTreeMap<Field, String>,
    build: String,
    icon: String,
    who: Who,
    mode: Option<Mode>,
    difficulty: Option<Level>,
    white_list: bool,
    offline: bool,
    auto_restart: bool,
    eula: bool,
    /// The version filled in from the jar; it gives way to that of another jar.
    guessed: String,
}

impl Form {
    fn text(&self, field: Field) -> &str {
        self.text.get(&field).map_or("", |t| t.trim())
    }
}

#[derive(Default)]
pub struct ServerNew {
    form: Form,
    other: text_editor::Content,
    versions: Option<Outcome<Vec<Listed>>>,
    builds: Option<Outcome<Vec<CoreBuild>>>,
    icons: Icons,
    asked: u64,
    advanced: bool,
    /// What is missing, after Create was pressed.
    wrong: Option<&'static str>,
}

/// What is to be made.
struct Order {
    name: String,
    pack: Option<PathBuf>,
    jar: Option<PathBuf>,
    config: ServerConfig,
    properties: Properties,
    core: CoreChoice,
    args: SettingsArgs,
    icon: Option<String>,
}

fn order(form: &Form, other: &str) -> Result<Order, &'static str> {
    let text = |field| Some(form.text(field).to_string()).filter(|t| !t.is_empty());
    let pack = (form.want == Want::Pack)
        .then(|| {
            let path = musutils::fs::expand(form.text(Field::Pack));
            let fits = path.is_absolute() && path.extension().is_some_and(|e| e == "mrpack");
            fits.then_some(path).ok_or(words::bad_pack())
        })
        .transpose()?;
    let jar = (form.want == Want::Own)
        .then(|| {
            let path = musutils::fs::expand(form.text(Field::Jar));
            let fits = path.is_absolute()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("jar"));
            fits.then_some(path).ok_or(words::not_jar())
        })
        .transpose()?;
    let name = form.text(Field::Name).to_string();
    let version = form.text(Field::Version);
    if pack.is_none() && name.is_empty() {
        return Err(words::bad_name());
    }
    if pack.is_none() && version.is_empty() {
        return Err(words::bad_version());
    }
    let address = match form.who {
        Who::Local => Some(Address::Localhost),
        Who::Every => Some(Address::All),
        Who::One => Some(
            form.text(Field::Address)
                .parse::<Address>()
                .map_err(|_| words::bad_address())?,
        ),
    };
    let number = |field, wrong| {
        text(field)
            .map(|t| t.parse::<u32>().ok().filter(|n| *n > 0).ok_or(wrong))
            .transpose()
    };
    let port = text(Field::Port)
        .map(|p| {
            p.parse::<u16>()
                .ok()
                .filter(|p| *p > 0)
                .ok_or(words::bad_port())
        })
        .transpose()?;
    let mut set = Vec::new();
    for line in other.lines().filter(|l| !l.trim().is_empty()) {
        let (key, value) = line.split_once('=').ok_or(words::bad_line())?;
        if key.trim().is_empty() {
            return Err(words::bad_line());
        }
        set.push((key.trim().to_string(), value.to_string()));
    }
    let args = SettingsArgs {
        address,
        port,
        ram: text(Field::Ram),
        java: text(Field::Java).map(PathBuf::from),
        jvm_args: text(Field::Jvm),
        auto_restart: Some(form.auto_restart),
        backup_before_start: number(Field::Keep, words::bad_keep())?,
        online_mode: form.offline.then_some(false),
        white_list: form.white_list.then_some(true),
        max_players: number(Field::MaxPlayers, words::bad_keep())?,
        gamemode: form.mode.map(|m| m.0),
        difficulty: form.difficulty.map(|d| d.0),
        motd: text(Field::Motd),
        icon: None,
        set,
    };
    let core = match form.want {
        Want::Plain | Want::Pack | Want::Own => CoreChoice::default(),
        _ => {
            let build =
                Some(form.build.as_str()).filter(|b| !b.is_empty() && *b != words::newest());
            CoreChoice::new(form.core, build)
        }
    };
    let mut properties = Properties::new_server();
    if let Some(seed) = text(Field::Seed) {
        properties.set("level-seed", &seed);
    }
    Ok(Order {
        name,
        pack,
        jar,
        config: ServerConfig::new(version),
        properties,
        core,
        args,
        icon: Some(form.icon.clone()).filter(|i| !i.is_empty()),
    })
}

/// Deletes a server that was not finished: it never ran, so nothing is lost.
pub(super) struct Unfinished {
    pub(super) servers: Servers,
    pub(super) name: Option<String>,
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if let Some(name) = &self.name {
            let _ = self.servers.delete(name);
        }
    }
}

/// The user accepted the EULA in the form.
async fn create(servers: Servers, order: Order, progress: Progress) -> Outcome<String> {
    let Order {
        name,
        pack,
        jar,
        mut config,
        mut properties,
        core,
        args,
        icon,
    } = order;
    let server = match &pack {
        Some(pack) => {
            let name = Some(name.as_str()).filter(|n| !n.is_empty());
            let told = progress.clone();
            let import = servers
                .import_mrpack(pack, name, move |done, total| {
                    told.stage(format!("{done}/{total}"));
                })
                .await
                .map_err(error)?;
            import.server
        }
        None => {
            args.clone().store(&mut config, &mut properties);
            match &jar {
                Some(jar) => servers.create_custom(&name, &config, &properties, jar),
                None => servers.create_with_core(&name, &config, &properties, &core),
            }
            .map_err(error)?
        }
    };
    let mut unfinished = Unfinished {
        servers: servers.clone(),
        name: Some(server.name.clone()),
    };
    if pack.is_some() {
        // What the form says goes over what the pack brought
        let mut server = servers.get(&server.name).map_err(error)?;
        let mut properties = server.properties().map_err(error)?;
        args.store(&mut server.config, &mut properties);
        servers.save(&server).map_err(error)?;
        server.save_properties(&properties).map_err(error)?;
    }
    server.accept_eula().map_err(error)?;
    let told = progress.clone();
    servers
        .install(&server.name, move |event| report(&told, event))
        .await
        .map_err(error)?;
    if let Some(icon) = icon {
        // A failure shows below, as that of the icon itself
        let _ = ensure(&icon);
        servers.set_icon(&server.name, Some(&icon)).map_err(error)?;
    }
    unfinished.name = None;
    Ok(words::created(&sanitize(&server.name)))
}

#[cfg(test)]
impl ServerNew {
    /// The jar and version that Create would use now.
    pub fn ordered(&self) -> Result<(Option<PathBuf>, String), &'static str> {
        let order = order(&self.form, "")?;
        Ok((order.jar, order.config.version_id))
    }
}

impl ServerNew {
    fn builds(&mut self) -> Effect<Message> {
        self.asked += 1;
        (self.builds, self.form.build) = (None, String::new());
        let modded = matches!(self.form.want, Want::Mods | Want::Plugins);
        let version = self.form.text(Field::Version).to_string();
        let listed = match &self.versions {
            Some(Ok(all)) => all.iter().any(|v| v.id == version),
            _ => !version.is_empty(),
        };
        if !modded || !listed {
            return Effect::none();
        }
        let (asked, core) = (self.asked, self.form.core);
        Do::Run(Task::future(async move {
            Message::Builds(asked, core_builds(core, &version).await.map_err(error))
        }))
        .into()
    }
}

fn cores(want: Want) -> Vec<CoreName> {
    let dir = match want {
        Want::Mods => "mods",
        Want::Plugins => "plugins",
        _ => return Vec::new(),
    };
    ServerCore::ALL
        .into_iter()
        .filter(|c| c.content_dir() == Some(dir))
        .map(CoreName)
        .collect()
}

/// Looks into the jar at `typed` for its Minecraft version.
fn guess(typed: String) -> Effect<Message> {
    Do::Run(Task::future(async move {
        let jar = musutils::fs::expand(typed.trim());
        let found = tokio::task::spawn_blocking(move || guess_version(&jar)).await;
        let found = found.ok().flatten().map(|v| sanitize(&v));
        Message::Guessed(typed, found)
    }))
    .into()
}

/// Minecraft 1.7 to 1.18.
fn log4shell(version: &str) -> bool {
    let minor = version
        .strip_prefix("1.")
        .and_then(|rest| rest.split(['.', '-']).next()?.parse::<u32>().ok());
    minor.is_some_and(|n| (7..=18).contains(&n))
}

impl Page for ServerNew {
    type Message = Message;

    fn open(&mut self, route: &Route, env: &Env) -> Effect<Message> {
        // What was typed stays while the user looks elsewhere
        let icons = Do::Run(Task::future(async {
            let icons = tokio::task::spawn_blocking(Icons::read).await;
            Message::Icons(icons.unwrap_or_default())
        }));
        let mut effect: Effect<Message> = icons.into();
        if let Route::ServerFrom(jar) = route {
            effect = effect
                .and_all(self.update(Message::Want(Want::Own), env))
                .and_all(self.update(Message::Text(Field::Jar, jar.clone()), env));
        }
        let have = matches!(self.versions, Some(Ok(_)));
        if have || env.fixed.is_some() {
            return effect;
        }
        effect.and(Do::Run(Task::future(async {
            let list = rmlib::core::version::fetch_list().await.map_err(error);
            Message::Versions(list.map(|all| {
                all.iter()
                    .filter_map(|v| {
                        let kind = v["type"].as_str()?;
                        let release = kind == "release";
                        (release || kind == "old_beta" || kind == "old_alpha").then_some(())?;
                        let id = sanitize(v["id"].as_str()?);
                        Some(Listed { id, release })
                    })
                    .collect()
            }))
        })))
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Want(want) => {
                self.form.want = want;
                if let Some(first) = cores(want).first() {
                    self.form.core = first.0;
                } else {
                    self.form.core = ServerCore::Vanilla;
                }
                return self.builds();
            }
            Message::Core(core) => {
                self.form.core = core;
                return self.builds();
            }
            Message::Browse(field) => {
                let ask = match field {
                    Field::Pack => {
                        Ask::file(words::pack_file()).filter((paths::archives(), &["mrpack"]))
                    }
                    Field::Jar => {
                        Ask::file(words::server_jar()).filter((words::server_jar(), &["jar"]))
                    }
                    _ => Ask::file(words::java()),
                };
                let typed = self.form.text.get(&field).map_or("", String::as_str);
                return pick::ask(env, ask.from(typed), move |picked| {
                    Message::Picked(field, picked)
                });
            }
            Message::Picked(field, picked) => {
                return pick::then(picked, |path| self.update(Message::Text(field, path), env));
            }
            Message::Text(field, text) => {
                let jar = (field == Field::Jar && text.trim().to_lowercase().ends_with(".jar"))
                    .then(|| text.clone());
                self.form.text.insert(field, text);
                self.wrong = None;
                if let Some(jar) = jar {
                    return guess(jar);
                }
                if field == Field::Version {
                    return self.builds();
                }
            }
            Message::Version(version) => {
                self.form.text.insert(Field::Version, version);
                self.wrong = None;
                return self.builds();
            }
            Message::Versions(found) => self.versions = Some(found),
            Message::Guessed(jar, found) => {
                let same = self.form.text.get(&Field::Jar) == Some(&jar);
                let version = self.form.text(Field::Version);
                if same && (version.is_empty() || version == self.form.guessed) {
                    self.form.guessed = found.unwrap_or_default();
                    let guessed = self.form.guessed.clone();
                    self.form.text.insert(Field::Version, guessed);
                    return self.builds();
                }
            }
            Message::Build(build) => self.form.build = build,
            Message::Builds(asked, found) if asked == self.asked => self.builds = Some(found),
            Message::Builds(..) => {}
            Message::Icon(icon) => self.form.icon = icon.unwrap_or_default(),
            Message::Icons(icons) => {
                let pictures = icons.pictures().map(Do::Image).collect();
                self.icons = icons;
                return Effect(pictures);
            }
            Message::Who(who) => self.form.who = who,
            Message::GameMode(mode) => self.form.mode = Some(mode),
            Message::Difficulty(level) => self.form.difficulty = Some(level),
            Message::WhiteList(on) => self.form.white_list = on,
            Message::Accounts(on) => self.form.offline = !on,
            Message::AutoRestart(on) => self.form.auto_restart = on,
            Message::Advanced => self.advanced = !self.advanced,
            Message::Other(action) => self.other.perform(action),
            Message::Eula(on) => {
                self.form.eula = on;
                self.wrong = None;
            }
            Message::CopyEula => {
                return Do::Run(iced::clipboard::write(EULA_URL.to_string())).into();
            }
            Message::Create => {
                if !self.form.eula {
                    self.wrong = Some(words::eula_needed());
                    return Effect::none();
                }
                let order = match order(&self.form, &self.other.text()) {
                    Ok(order) => order,
                    Err(wrong) => {
                        self.wrong = Some(wrong);
                        return Effect::toast(Kind::Warning, wrong);
                    }
                };
                let servers = servers(env);
                let name = order.name.clone();
                let shown = match &order.pack {
                    Some(pack) if name.is_empty() => crate::shared::file_name(pack),
                    _ => sanitize(&name),
                };
                let job = Job::online(
                    words::creating(&shown),
                    Changed::Servers,
                    move |progress| async move { create(servers()?, order, progress).await },
                )
                .whole();
                // The job tells how far it is; the list shows the server
                let route = Route::Section(Section::Servers);
                (self.form, self.wrong) = (Form::default(), None);
                self.other = text_editor::Content::new();
                return Effect::from(Do::Start(job)).and(Do::Go(route));
            }
        }
        Effect::none()
    }

    fn header<'a>(&'a self, _: &'a Env) -> Header<'a, Message> {
        Header {
            crumbs: vec![(
                Section::Servers.title().to_string(),
                Route::Section(Section::Servers),
            )],
            ..Header::new(words::new())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let form = &self.form;
        let field = |field: Field, id, hint: &str| {
            let now = self.form.text.get(&field).map_or("", String::as_str);
            input::field(ui, id, hint, now, false, move |t| Message::Text(field, t))
        };
        let pair = |a: Element<'a, Message>, b: Element<'a, Message>| {
            Element::from(row![container(a).width(Fill), container(b).width(Fill)].spacing(12))
        };

        let want = segments(
            ui,
            [
                (Want::Plain, Segment::Word(words::plain())),
                (Want::Mods, Segment::Word(words::mods())),
                (Want::Plugins, Segment::Word(words::plugins())),
                (Want::Pack, Segment::Word(words::from_pack())),
                (Want::Own, Segment::Word(words::own())),
            ],
            form.want,
            Message::Want,
        );
        let mut what = column![want].spacing(12);
        if form.want == Want::Pack {
            let path = field(Field::Pack, "pack", "~/Downloads/pack.mrpack");
            what = what.push(labelled(
                ui,
                words::pack_file(),
                path::with_browse(ui, path, Message::Browse(Field::Pack)),
                Some(words::pack_help()),
                None,
            ));
        } else {
            let own = form.want == Want::Own;
            if own {
                let path = field(Field::Jar, "jar", "~/Downloads/server.jar");
                what = what.push(labelled(
                    ui,
                    words::server_jar(),
                    path::with_browse(ui, path, Message::Browse(Field::Jar)),
                    Some(words::own_help()),
                    None,
                ));
            }
            let typed = field(Field::Version, "version", "1.21.1");
            let version: Element<_> = match &self.versions {
                Some(Ok(all)) => {
                    let chosen = Some(form.text(Field::Version).to_string());
                    let chosen = chosen.filter(|v| !v.is_empty());
                    let ids = all.iter().filter(|v| own || v.release);
                    let ids: Vec<String> = ids.map(|v| v.id.clone()).collect();
                    let list = select(ui, ids, chosen, Message::Version);
                    row![typed, list].spacing(8).into()
                }
                _ => typed.into(),
            };
            let failed = matches!(self.versions, Some(Err(_)));
            let version = labelled(
                ui,
                words::version(),
                version,
                failed.then_some(words::versions_failed()),
                None,
            );
            let cores = cores(form.want);
            if cores.is_empty() {
                what = what.push(version);
            } else {
                let core = select(ui, cores, Some(CoreName(form.core)), |c| Message::Core(c.0));
                let core = labelled(ui, words::core(), core, None, None);
                let build: Element<_> = match &self.builds {
                    Some(Ok(all)) if !all.is_empty() => {
                        let mut ids = vec![words::newest().to_string()];
                        ids.extend(all.iter().map(|b| b.id.clone()));
                        let chosen = Some(form.build.clone()).filter(|b| !b.is_empty());
                        let chosen = chosen.unwrap_or_else(|| words::newest().into());
                        select(ui, ids, Some(chosen), Message::Build)
                    }
                    Some(Ok(_)) => ui.muted(words::no_build()).color(ui.c.warning.text).into(),
                    Some(Err(e)) => ui.muted(e.as_str()).color(ui.c.error.text).into(),
                    None => ui.muted(words::newest()).into(),
                };
                let build = labelled(ui, words::build(), build, None, None);
                what = what.push(core).push(pair(version, build));
            }
        }

        let name_help = (form.want == Want::Pack).then_some(words::pack_name_help());
        let name = field(Field::Name, "name", "");
        let chosen = Some(form.icon.as_str()).filter(|name| !name.is_empty());
        let icon = icon_grid(ui, &env.images, &self.icons, chosen, Message::Icon);
        let named = pair(
            labelled(ui, words::name(), name, name_help, None),
            labelled(ui, words::icon(), icon, None, None),
        );

        let who = segments(
            ui,
            [
                (Who::Local, Segment::Word(words::local())),
                (Who::Every, Segment::Word(words::every())),
                (Who::One, Segment::Word(words::one())),
            ],
            form.who,
            Message::Who,
        );
        let one = (form.who == Who::One).then(|| {
            let address = field(Field::Address, "address", "192.0.2.10");
            labelled(ui, words::one(), address, Some(words::one_help()), None)
        });
        let connect = column![
            who,
            one,
            pair(
                labelled(
                    ui,
                    words::port(),
                    field(Field::Port, "port", "25565"),
                    None,
                    None
                ),
                labelled(
                    ui,
                    words::ram(),
                    field(Field::Ram, "ram", "4G"),
                    Some(words::ram_help()),
                    None
                ),
            )
        ]
        .spacing(12);

        let modes = [
            GameMode::Survival,
            GameMode::Creative,
            GameMode::Adventure,
            GameMode::Spectator,
        ];
        let levels = [
            Difficulty::Peaceful,
            Difficulty::Easy,
            Difficulty::Normal,
            Difficulty::Hard,
        ];
        let mode = select(
            ui,
            modes.map(Mode).to_vec(),
            Some(form.mode.unwrap_or(Mode(GameMode::Survival))),
            Message::GameMode,
        );
        let level = select(
            ui,
            levels.map(Level).to_vec(),
            Some(form.difficulty.unwrap_or(Level(Difficulty::Easy))),
            Message::Difficulty,
        );
        let rules = column![
            pair(
                labelled(ui, words::gamemode(), mode, None, None),
                labelled(ui, words::difficulty(), level, None, None),
            ),
            pair(
                labelled(
                    ui,
                    words::max_players(),
                    field(Field::MaxPlayers, "max", "20"),
                    None,
                    None
                ),
                labelled(
                    ui,
                    words::seed(),
                    field(Field::Seed, "seed", ""),
                    None,
                    None
                ),
            )
        ]
        .spacing(12);

        let toggle = text_button(ui, words::advanced())
            .icon(if self.advanced {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            })
            .ghost()
            .on_press(Message::Advanced);
        let advanced = self.advanced.then(|| {
            let other = text_editor(&self.other)
                .on_action(Message::Other)
                .font(ui.fonts.mono)
                .size(ui.sm())
                .height(96);
            column![
                labelled(
                    ui,
                    words::motd(),
                    field(Field::Motd, "motd", ""),
                    None,
                    None
                ),
                switch(ui, words::white_list(), form.white_list, Message::WhiteList),
                switch(ui, words::accounts(), !form.offline, Message::Accounts),
                switch(
                    ui,
                    words::auto_restart(),
                    form.auto_restart,
                    Message::AutoRestart
                ),
                labelled(
                    ui,
                    words::keep(),
                    field(Field::Keep, "keep", ""),
                    Some(words::keep_help()),
                    None
                ),
                labelled(
                    ui,
                    words::java(),
                    path::with_browse(
                        ui,
                        field(Field::Java, "java", ""),
                        Message::Browse(Field::Java),
                    ),
                    Some(words::java_help()),
                    None
                ),
                labelled(ui, words::jvm(), field(Field::Jvm, "jvm", ""), None, None),
                labelled(ui, words::other(), other, None, None),
            ]
            .spacing(12)
        });

        let warn = |text: &str| note(ui, Icon::Warning, ui.c.warning.text, text.to_string());
        let open = form.who != Who::Local;
        let version = form.text(Field::Version);
        let warnings = column![
            open.then(|| note(
                ui,
                Icon::Info,
                ui.c.text_muted,
                words::forward().to_string()
            )),
            (open && form.offline).then(|| warn(words::open_warning())),
            (form.want != Want::Pack && log4shell(version)).then(|| warn(words::log4shell())),
            (form.core == ServerCore::Folia && form.want == Want::Plugins)
                .then(|| warn(words::folia())),
        ]
        .spacing(8);
        let eula = column![
            check(ui, words::eula(), form.eula, Message::Eula),
            ui.small(words::eula_why()).color(ui.c.text_muted),
            text_button(ui, words::eula_link())
                .icon(Icon::Copy)
                .small()
                .ghost()
                .on_press(Message::CopyEula),
        ]
        .spacing(4);
        let create = text_button(ui, words::create())
            .icon(Icon::Plus)
            .primary()
            .on_press(Message::Create);
        let wrong = self.wrong.map(|w| ui.small(w).color(ui.c.error.text));
        let side = column![warnings, eula, wrong, create].spacing(16);

        let main = column![
            section(ui, words::want(), None, None, what),
            section(ui, words::name_and_icon(), None, None, named),
            section(ui, words::connect(), None, None, connect),
            section(ui, words::rules(), None, None, rules),
            column![toggle, advanced].spacing(12),
        ]
        .spacing(24);
        if ui.page_width() >= 760.0 {
            row![container(main).width(Fill), container(side).width(280)]
                .spacing(32)
                .into()
        } else {
            column![main, side].spacing(24).into()
        }
    }
}
