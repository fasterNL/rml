//! Minecraft versions, mod loaders and Java on this computer and elsewhere.

use std::path::PathBuf;
use std::sync::Arc;

use iced::keyboard::Key;
use iced::widget::{Id, column, container, row, space};
use iced::{Center, Fill, Task};
use rmlib::core::java::{JavaInstall, JavaKind, JavaProvider};
use rmlib::core::version::ErrorType;
use rmlib::core::version::install::{InstallOptions, install_with, resolve_installation_paths};
#[cfg(feature = "discord")]
use rmlib::extra::instances::PlayEvent;
use rmlib::extra::server::{ServerCore, core_builds};

use super::{Env, Header, Page};
use crate::gui::effect::{Do, Effect};
use crate::gui::games::Spec;
use crate::gui::icons::Icon;
use crate::gui::images::block;
use crate::gui::pick::{self, Ask};
use crate::gui::route::{Route, Section};
use crate::gui::strings::path as paths;
use crate::gui::strings::{self, versions as words};
use crate::gui::tasks::{Changed, Job, Progress};
use crate::gui::theme::LG;
use crate::gui::widgets::Element;
use crate::gui::widgets::button::{icon_button, surface, text_button};
use crate::gui::widgets::data::{badge, list};
use crate::gui::widgets::dialog::{Confirm, Dialog};
use crate::gui::widgets::feedback::{self, Kind};
use crate::gui::widgets::input::{self, Segment, check, segments, select, switch};
use crate::gui::widgets::path::{self, Act};
#[cfg(feature = "discord")]
use crate::shared::discord::Game;
use crate::shared::text::{clean, sanitize};
use crate::shared::versions::{installed, installed_loaders, numbers, releases};
use crate::shared::{Outcome, error};

const FIND: &str = "versions-find";
const PART: usize = 60;
const MAJORS: [u32; 6] = [8, 16, 17, 21, 25, 27];
/// Client loaders, then what servers are made of besides them.
const LOADERS: [&str; 4] = ["fabric", "quilt", "neoforge", "forge"];
const CORES: [ServerCore; 7] = [
    ServerCore::Paper,
    ServerCore::Folia,
    ServerCore::Purpur,
    ServerCore::Fabric,
    ServerCore::Quilt,
    ServerCore::NeoForge,
    ServerCore::Forge,
];

/// Where all of it is.
#[derive(Clone, Debug, Default)]
pub struct Dirs {
    versions: PathBuf,
    libs: PathBuf,
    assets: PathBuf,
    runtime: PathBuf,
}

/// A version in the list of Mojang.
#[derive(Clone, Debug)]
pub struct Listed {
    id: String,
    kind: String,
    released: String,
    changed: String,
    url: String,
}

#[derive(Clone, Debug, Default)]
pub struct Local {
    dirs: Dirs,
    /// Id and loaders.
    installed: Vec<(String, Vec<String>)>,
    /// Version id and the instances set to it.
    users: Vec<(String, String)>,
    java: Vec<JavaInstall>,
    /// Installed versions and the Java each needs.
    needs: Vec<(String, u32)>,
}

impl Local {
    fn has(&self, id: &str) -> bool {
        self.installed.iter().any(|(here, _)| here == id)
    }

    fn users(&self, id: &str) -> Vec<&str> {
        let users = self.users.iter().filter(|(version, _)| version == id);
        users.map(|(_, name)| name.as_str()).collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Minecraft,
    Loaders,
    Java,
}

#[derive(Clone, Debug)]
struct InstallForm {
    /// None installs from a JSON file.
    id: Option<String>,
    json: String,
    wrong: bool,
    parts: [bool; 4],
    soft: bool,
}

#[derive(Clone, Debug)]
struct JavaForm {
    by_version: bool,
    major: u32,
    version: String,
    provider: usize,
    component: String,
}

impl Default for JavaForm {
    fn default() -> Self {
        Self {
            by_version: false,
            major: 21,
            version: String::new(),
            provider: 0,
            component: String::new(),
        }
    }
}

enum Open {
    Install(InstallForm),
    Java(JavaForm),
}

type Builds = Outcome<Arc<Vec<(String, bool)>>>;

#[derive(Default)]
pub struct Versions {
    tab: Tab,
    local: Option<Outcome<Arc<Local>>>,
    remote: Option<Outcome<Arc<Vec<Listed>>>>,
    asked: u64,
    kind: usize,
    find: String,
    more: usize,
    chosen: Option<String>,
    /// The Java the chosen version needs.
    needed: Option<u32>,
    /// A place in [`LOADERS`], or after them the server cores.
    loader: usize,
    core: ServerCore,
    game: Option<String>,
    builds: Option<Builds>,
    asked_builds: u64,
    stable: bool,
    open: Option<Open>,
}

#[derive(Clone, Debug)]
pub enum Message {
    Local(u64, Outcome<Arc<Local>>),
    Remote(Outcome<Arc<Vec<Listed>>>),
    Reload,
    Tab(Tab),
    Kind(usize),
    Find(String),
    More,
    Choose(String),
    Needed(String, Option<u32>),
    Go(Route),
    Copy,
    AskInstall(Option<String>),
    Json(String),
    BrowseJson,
    Path(Act),
    PickedJson(crate::gui::pick::Picked),
    Part(usize, bool),
    Soft(bool),
    Install,
    Verify(String, bool),
    AskRemove(String),
    Remove(String),
    Loader(usize),
    Core(ServerCore),
    Game(String),
    Builds(u64, Builds),
    Stable(bool),
    InstallLoader(String),
    AskJava,
    ByVersion(bool),
    Major(u32),
    Version(String),
    Provider(usize),
    Component(String),
    InstallJava,
    VerifyJava(String, bool),
    AskRemoveJava(String),
    RemoveJava(String),
    Close,
}

/// Reads what is on this computer. In tests everything is next to the instances.
fn read(env: &Env, asked: u64) -> Task<Message> {
    let instances = env.instances();
    let fixed = env.fixed.as_ref().and_then(|i| i.root().parent());
    let fixed = fixed.map(PathBuf::from);
    let tested = fixed.is_some();
    let read = async move {
        let work = move || {
            let dirs = match fixed {
                Some(root) => Dirs {
                    versions: root.join("versions"),
                    libs: root.join("libraries"),
                    assets: root.join("assets"),
                    runtime: root.join("runtime"),
                },
                None => {
                    let found = resolve_installation_paths(None, None, None).map_err(error)?;
                    let paths = rmlib::core::config::Paths::load().map_err(error)?;
                    Dirs {
                        versions: found.3,
                        libs: found.4,
                        assets: found.5,
                        runtime: paths.runtime_pathbuf(),
                    }
                }
            };
            let installed: Vec<_> = installed(&dirs.versions)
                .into_iter()
                .map(|id| {
                    let loaders = installed_loaders(&dirs.versions, &id);
                    (id, loaders)
                })
                .collect();
            let instances = instances()?;
            let users = instances.names().unwrap_or_default().into_iter();
            let users = users.filter_map(|name| {
                let version = instances.get(&name).ok()?.config.version_id?;
                Some((version, name))
            });
            let users = users.collect();
            let mut java = rmlib::core::java::available_java(&dirs.runtime);
            if tested {
                // Not that of the machine
                java.retain(|j| j.executable.starts_with(&dirs.runtime));
            }
            Ok::<_, String>(Local {
                dirs,
                installed,
                users,
                java,
                needs: Vec::new(),
            })
        };
        let done = tokio::task::spawn_blocking(work).await;
        let mut local: Local = done.unwrap_or_else(|_| Err(strings::internal_error().into()))?;
        for (id, _) in &local.installed {
            if let Ok(major) = rmlib::core::java::java_major(&local.dirs.versions, id).await {
                local.needs.push((id.clone(), major));
            }
        }
        Ok::<_, String>(Arc::new(local))
    };
    Task::future(async move { Message::Local(asked, read.await.map_err(|e| clean(&e))) })
}

async fn fetch() -> Outcome<Arc<Vec<Listed>>> {
    let list = rmlib::core::version::fetch_list().await.map_err(error)?;
    let listed = list.iter().map(|version| {
        let text = |key: &str| sanitize(version[key].as_str().unwrap_or(""));
        Listed {
            id: text("id"),
            kind: text("type"),
            released: text("releaseTime"),
            changed: text("time"),
            url: text("url"),
        }
    });
    Ok(Arc::new(listed.collect()))
}

async fn loader_builds(loader: usize, core: ServerCore, game: String) -> Builds {
    #[cfg(any(
        feature = "fabric",
        feature = "quilt",
        feature = "neoforge",
        feature = "forge"
    ))]
    let plain = |all: Vec<String>| {
        let stable = |v: &String| !v.contains("beta") && !v.contains("alpha");
        all.into_iter()
            .map(|v| (v.clone(), stable(&v)))
            .collect::<Vec<_>>()
    };
    let found: Vec<(String, bool)> = match LOADERS.get(loader) {
        #[cfg(feature = "fabric")]
        Some(&"fabric") => plain(
            rmlib::extra::fabric::fetch_list(&game)
                .await
                .map_err(error)?,
        ),
        #[cfg(feature = "quilt")]
        Some(&"quilt") => plain(
            rmlib::extra::quilt::fetch_list(&game)
                .await
                .map_err(error)?,
        ),
        #[cfg(feature = "neoforge")]
        Some(&"neoforge") => plain(
            rmlib::extra::neoforge::fetch_list(&game)
                .await
                .map_err(error)?,
        ),
        // Too old for Forge: an empty list, not an error
        #[cfg(feature = "forge")]
        Some(&"forge") if numbers(&game).0 < vec![1, 6] => Vec::new(),
        #[cfg(feature = "forge")]
        Some(&"forge") => plain(
            rmlib::extra::forge::fetch_list(&game)
                .await
                .map_err(error)?,
        ),
        Some(other) => return Err(words::no_support(other)),
        None => core_builds(core, &game)
            .await
            .map_err(error)?
            .into_iter()
            .map(|b| (b.id, b.stable))
            .collect(),
    };
    Ok(Arc::new(found))
}

/// What a loader needs of Minecraft, while the task can still be stopped.
async fn install_game(version: &str, progress: &Progress) -> Outcome<()> {
    let options = InstallOptions {
        version_id: Some(version.into()),
        ..InstallOptions::default()
    };
    let told = progress.clone();
    let work = install_with(&options, move |event| told.install(event));
    match progress.bytes.track(work).await {
        // The installation of the loader tries again and says what is missing
        Ok(()) | Err(ErrorType::Incomplete { .. } | ErrorType::Java(_)) => Ok(()),
        Err(e) => Err(clean(&e.to_string())),
    }
}

async fn install_loader(loader: &'static str, game: String, build: String) -> Outcome<()> {
    match loader {
        #[cfg(feature = "fabric")]
        "fabric" => rmlib::extra::fabric::install(game, build, None, None, None)
            .await
            .map_err(error),
        #[cfg(feature = "quilt")]
        "quilt" => rmlib::extra::quilt::install(game, build, None, None, None)
            .await
            .map_err(error),
        #[cfg(feature = "neoforge")]
        "neoforge" => rmlib::extra::neoforge::install(game, build, None, None, None)
            .await
            .map_err(error),
        #[cfg(feature = "forge")]
        "forge" => rmlib::extra::forge::install(game, build, None, None, None)
            .await
            .map_err(error),
        _ => Err(words::no_support_for(loader, &game, &build)),
    }
}

impl Versions {
    fn local(&self) -> Option<&Arc<Local>> {
        self.local.as_ref()?.as_ref().ok()
    }

    fn load(&mut self, env: &Env) -> Effect<Message> {
        self.asked += 1;
        Do::Run(read(env, self.asked)).into()
    }

    fn fetch(&self, env: &Env) -> Effect<Message> {
        // Tests ask no network
        if env.fixed.is_some() {
            return Effect::none();
        }
        Do::Run(Task::future(async {
            Message::Remote(fetch().await.map_err(|e| clean(&e)))
        }))
        .into()
    }

    /// The versions of the chosen kind, the newest first.
    fn shown(&self) -> Vec<String> {
        let remote: &[Listed] = match &self.remote {
            Some(Ok(list)) => list,
            _ => &[],
        };
        let kinds = ["release", "snapshot", "old_beta", "old_alpha"];
        let here = self.local().map(|l| &l.installed[..]).unwrap_or_default();
        let mut ids: Vec<&str> = match kinds.get(self.kind) {
            Some(kind) => {
                let all = remote.iter().filter(|v| v.kind == *kind);
                all.map(|v| v.id.as_str()).collect()
            }
            None => Vec::new(),
        };
        if self.kind >= kinds.len() {
            // Installed ones that Mojang does not list come first
            let own = here.iter().map(|(id, _)| id.as_str());
            ids = own
                .filter(|id| self.kind == 4 || !remote.iter().any(|v| v.id == *id))
                .collect();
            if self.kind == 5 {
                ids.extend(remote.iter().map(|v| v.id.as_str()));
            }
        }
        let find = self.find.to_lowercase();
        ids.retain(|id| id.to_lowercase().contains(&find));
        ids.into_iter().map(str::to_string).collect()
    }

    fn releases(&self) -> Vec<String> {
        let mut all: Vec<String> = match &self.remote {
            Some(Ok(list)) => list
                .iter()
                .filter(|v| v.kind == "release")
                .map(|v| v.id.clone())
                .collect(),
            _ => Vec::new(),
        };
        if all.is_empty() {
            let here = self.local().into_iter().flat_map(|l| &l.installed);
            all = here.map(|(id, _)| id.clone()).collect();
            all.sort_by_cached_key(|id| std::cmp::Reverse(numbers(id)));
        }
        all
    }

    fn builds(&mut self, env: &Env) -> Effect<Message> {
        self.asked_builds += 1;
        self.builds = None;
        if self.game.is_none() {
            self.game = self.releases().into_iter().next();
        }
        let Some(game) = self.game.clone() else {
            return Effect::none();
        };
        if env.fixed.is_some() {
            return Effect::none();
        }
        let (asked, loader, core) = (self.asked_builds, self.loader, self.core);
        Do::Run(Task::future(async move {
            let found = loader_builds(loader, core, game).await;
            Message::Builds(asked, found.map_err(|e| clean(&e)))
        }))
        .into()
    }

    /// Whether a game of this version or of an instance that uses it runs.
    fn runs(&self, env: &Env, id: &str) -> bool {
        let users = self.local().map(|l| l.users(id)).unwrap_or_default();
        env.games.is_active(&Spec::version_key(id))
            || users
                .iter()
                .any(|name| env.games.is_active(&Spec::instance_key(name)))
    }

    fn install(&mut self, env: &Env) -> Effect<Message> {
        let Some(Open::Install(form)) = &mut self.open else {
            return Effect::none();
        };
        let json = form.id.is_none().then(|| {
            let path = musutils::fs::expand(form.json.trim());
            form.wrong = !super::is_full(&form.json);
            path
        });
        if form.wrong || !form.parts.contains(&true) {
            return Effect::none();
        }
        let form = form.clone();
        if let Some(id) = &form.id
            && self.runs(env, id)
        {
            return Effect::toast(Kind::Warning, words::running());
        }
        self.open = None;
        let [iclient, ilibs, iassets, ijava] = form.parts;
        let options = InstallOptions {
            version_id: form.id.clone(),
            json_path: json,
            soft: form.soft,
            iclient,
            ilibs,
            iassets,
            ijava,
            ..InstallOptions::default()
        };
        let name = sanitize(form.id.as_deref().unwrap_or(&form.json));
        let title = words::installing(&name);
        #[cfg(feature = "discord")]
        let tested = env.fixed.is_some();
        Do::Start(Job::online(
            title,
            Changed::Library,
            move |progress| async move {
                let told = progress.clone();
                #[cfg(feature = "discord")]
                let discord = if tested {
                    None
                } else {
                    Game::of_installation(options.version_id.as_deref())
                };
                let work = install_with(&options, |event| {
                    #[cfg(feature = "discord")]
                    if let Some(discord) = &discord {
                        discord.event(&PlayEvent::Install(event));
                    }
                    told.install(event);
                });
                let done = progress.bytes.track(work).await;
                #[cfg(feature = "discord")]
                if let Some(discord) = discord {
                    discord.close_later(std::time::Duration::ZERO);
                }
                done.map_err(|e| clean(&e.to_string()))?;
                Ok(words::installed(&name))
            },
        ))
        .into()
    }

    fn install_java(&mut self, env: &Env) -> Effect<Message> {
        let (Some(local), Some(Open::Java(form))) = (self.local(), &self.open) else {
            return Effect::none();
        };
        if env.games.active().next().is_some() {
            return Effect::toast(Kind::Warning, words::java_running());
        }
        let (form, dirs) = (form.clone(), local.dirs.clone());
        if form.by_version && form.version.trim().is_empty() {
            return Effect::none();
        }
        self.open = None;
        let provider = match form.provider {
            1 => JavaProvider::Adoptium,
            2 => JavaProvider::OpenJdk,
            _ => JavaProvider::Mojang,
        };
        let name = if form.by_version {
            sanitize(form.version.trim())
        } else {
            words::java(form.major)
        };
        let title = words::installing(&name);
        Do::Start(Job::online(
            title,
            Changed::Library,
            move |progress| async move {
                let told = progress.clone();
                let on_event = move |event| told.install(event);
                let failed = |e: rmlib::core::version::ErrorType| clean(&e.to_string());
                let work = async {
                    if form.by_version {
                        let id = form.version.trim().to_string();
                        let file = dirs.versions.join(&id).join(format!("{id}.json"));
                        let text = match std::fs::read_to_string(file) {
                            Ok(text) => text,
                            Err(_) => rmlib::core::version::get_version_json(id)
                                .await
                                .map_err(failed)?,
                        };
                        let json = serde_json::from_str(&text).map_err(error)?;
                        rmlib::core::java::install_java_for_version(
                            &json,
                            provider,
                            &dirs.runtime,
                            on_event,
                        )
                        .await
                        .map_err(failed)?;
                    } else {
                        let major = form.major;
                        let own = Some(form.component.trim().to_string());
                        let component = own
                            .filter(|c| !c.is_empty())
                            .or_else(|| match provider {
                                JavaProvider::Mojang => {
                                    rmlib::core::java::component_for_major(major).map(String::from)
                                }
                                JavaProvider::Adoptium => Some(format!("adoptium-java-{major}")),
                                JavaProvider::OpenJdk => Some(format!("openjdk-{major}")),
                            })
                            .ok_or_else(|| words::no_mojang_java(major))?;
                        rmlib::core::java::install_java_runtime_with_provider(
                            &component,
                            major,
                            provider,
                            &dirs.runtime,
                            on_event,
                        )
                        .await
                        .map_err(failed)?;
                    }
                    Ok::<_, String>(())
                };
                progress.bytes.track(work).await?;
                Ok(words::installed(&name))
            },
        ))
        .into()
    }
}

impl Page for Versions {
    type Message = Message;

    fn open(&mut self, _: &Route, env: &Env) -> Effect<Message> {
        self.open = None;
        let effect = self.load(env);
        match self.remote {
            Some(Ok(_)) => effect,
            _ => effect.and_all(self.fetch(env)),
        }
    }

    fn changed(&mut self, what: Changed, env: &Env) -> Effect<Message> {
        match what {
            Changed::Library => self.load(env),
            Changed::Servers => Effect::none(),
        }
    }

    fn update(&mut self, message: Message, env: &Env) -> Effect<Message> {
        match message {
            Message::Local(asked, _) if asked != self.asked => {}
            Message::Local(_, local) => self.local = Some(local),
            Message::Remote(remote) => self.remote = Some(remote),
            Message::Reload => {
                self.remote = None;
                return self.load(env).and_all(self.fetch(env));
            }
            Message::Tab(tab) => {
                self.tab = tab;
                if tab == Tab::Loaders && self.builds.is_none() {
                    return self.builds(env);
                }
            }
            Message::Kind(kind) => (self.kind, self.more) = (kind, 0),
            Message::Find(find) => (self.find, self.more) = (find, 0),
            Message::More => self.more += PART,
            Message::Choose(id) => {
                (self.chosen, self.needed) = (Some(id.clone()), None);
                let Some(dirs) = self.local().map(|l| l.dirs.clone()) else {
                    return Effect::none();
                };
                // Only an installed one says it without the network
                return Do::Run(Task::future(async move {
                    let found = rmlib::core::java::java_major(&dirs.versions, &id).await;
                    Message::Needed(id, found.ok())
                }))
                .into();
            }
            Message::Needed(id, major) => {
                if self.chosen.as_ref() == Some(&id) {
                    self.needed = major;
                }
            }
            Message::Go(route) => return Do::Go(route).into(),
            Message::Copy => {
                let json = match (self.tab, self.local(), &self.builds) {
                    (Tab::Minecraft, ..) => serde_json::to_string_pretty(&self.shown()),
                    (Tab::Loaders, _, Some(Ok(builds))) => serde_json::to_string_pretty(
                        &builds.iter().map(|b| &b.0).collect::<Vec<_>>(),
                    ),
                    (Tab::Java, Some(local), _) => serde_json::to_string_pretty(
                        &local
                            .java
                            .iter()
                            .map(|j| {
                                serde_json::json!({
                                    "name": j.name,
                                    "version": j.version,
                                    "executable": j.executable,
                                })
                            })
                            .collect::<Vec<_>>(),
                    ),
                    _ => return Effect::none(),
                };
                let text = json.unwrap_or_default();
                return Effect::from(Do::Run(iced::clipboard::write(text)))
                    .and_all(Effect::toast(Kind::Info, words::copied()));
            }
            Message::AskInstall(id) => {
                self.open = Some(Open::Install(InstallForm {
                    id,
                    json: String::new(),
                    wrong: false,
                    parts: [true; 4],
                    soft: true,
                }));
            }
            Message::Path(act) => return act.effect(),
            Message::BrowseJson => {
                let ask = Ask::file(words::json_path()).filter((paths::json(), &["json"]));
                return pick::ask(env, ask, Message::PickedJson);
            }
            Message::PickedJson(picked) => {
                return pick::then(picked, |path| self.update(Message::Json(path), env));
            }
            Message::Json(text) => {
                if let Some(Open::Install(form)) = &mut self.open {
                    (form.json, form.wrong) = (text, false);
                }
            }
            Message::Part(part, on) => {
                if let Some(Open::Install(form)) = &mut self.open {
                    form.parts[part] = on;
                }
            }
            Message::Soft(on) => {
                if let Some(Open::Install(form)) = &mut self.open {
                    form.soft = on;
                }
            }
            Message::Install => return self.install(env),
            Message::Verify(id, repair) => {
                if repair && self.runs(env, &id) {
                    return Effect::toast(Kind::Warning, words::running());
                }
                let Some(dirs) = self.local().map(|l| l.dirs.clone()) else {
                    return Effect::none();
                };
                let name = sanitize(&id);
                let title = words::checking(&name);
                return Do::Start(Job::online(
                    title,
                    Changed::Library,
                    move |progress| async move {
                        let told = progress.clone();
                        let check = rmlib::core::version::install::verify_installation_with(
                            &id,
                            &dirs.versions,
                            &dirs.libs,
                            &dirs.assets,
                            repair,
                            move |event| told.install(event),
                        );
                        let found = progress.bytes.track(check).await;
                        let found = found.map_err(|e| clean(&e.to_string()))?;
                        if found.missing.is_empty() && found.corrupt.is_empty() {
                            return Ok(format!("{name}: {}", words::fine()));
                        }
                        let (missing, corrupt) = (found.missing.len(), found.corrupt.len());
                        Err(words::damaged(missing, corrupt, found.repaired))
                    },
                ))
                .into();
            }
            Message::AskRemove(id) => {
                if self.runs(env, &id) {
                    return Effect::toast(Kind::Warning, words::running());
                }
                let users = self.local().map(|l| l.users(&id)).unwrap_or_default();
                let users: Vec<String> = users.into_iter().map(sanitize).collect();
                let mut text = words::remove_text().to_string();
                if !users.is_empty() {
                    text = format!("{} {text}", words::used_by(&users.join(", ")));
                }
                return Do::Confirm(Confirm {
                    title: words::remove_what(&sanitize(&id)),
                    text,
                    button: words::remove(),
                    danger: true,
                    word: None,
                    yes: Message::Remove(id),
                })
                .into();
            }
            Message::Remove(id) => {
                if self.runs(env, &id) {
                    return Effect::toast(Kind::Warning, words::running());
                }
                let Some(dirs) = self.local().map(|l| l.dirs.clone()) else {
                    return Effect::none();
                };
                if self.chosen.as_ref() == Some(&id) {
                    self.chosen = None;
                }
                let name = sanitize(&id);
                let key = Spec::version_key(&id);
                let title = words::removing(&name);
                let job = Job::files(title, Changed::Library, move || {
                    rmlib::core::version::remove_version(&dirs.versions, &id).map_err(error)?;
                    Ok(words::removed(&name))
                });
                return Do::Start(job.holds(key)).into();
            }
            Message::Loader(loader) => {
                self.loader = loader;
                return self.builds(env);
            }
            Message::Core(core) => {
                self.core = core;
                return self.builds(env);
            }
            Message::Game(game) => {
                self.game = Some(game);
                return self.builds(env);
            }
            Message::Builds(asked, found) => {
                if asked == self.asked_builds {
                    self.builds = Some(found);
                }
            }
            Message::Stable(on) => self.stable = on,
            Message::InstallLoader(build) => {
                let (Some(loader), Some(game)) = (LOADERS.get(self.loader), self.game.clone())
                else {
                    return Effect::none();
                };
                if self.runs(env, &game) {
                    return Effect::toast(Kind::Warning, words::running());
                }
                let loader: &'static str = loader;
                let name = sanitize(&words::loader_for(loader, &build, &game));
                let title = words::installing(&name);
                return Do::Start(Job::online(
                    title,
                    Changed::Library,
                    move |progress| async move {
                        if matches!(loader, "neoforge" | "forge") {
                            install_game(&game, &progress).await?;
                            // Their installers are programs that would go on without us
                            progress.whole(true);
                        }
                        let work = install_loader(loader, game, build);
                        progress.bytes.track(work).await?;
                        Ok(words::installed(&name))
                    },
                ))
                .into();
            }
            Message::AskJava => self.open = Some(Open::Java(JavaForm::default())),
            Message::ByVersion(on) => {
                if let Some(Open::Java(form)) = &mut self.open {
                    form.by_version = on;
                }
            }
            Message::Major(major) => {
                if let Some(Open::Java(form)) = &mut self.open {
                    form.major = major;
                    // Mojang has none of it
                    if major == 27 {
                        form.provider = 2;
                    }
                }
            }
            Message::Version(version) => {
                if let Some(Open::Java(form)) = &mut self.open {
                    form.version = version;
                }
            }
            Message::Provider(provider) => {
                if let Some(Open::Java(form)) = &mut self.open {
                    form.provider = provider;
                }
            }
            Message::Component(component) => {
                if let Some(Open::Java(form)) = &mut self.open {
                    form.component = component;
                }
            }
            Message::InstallJava => return self.install_java(env),
            Message::VerifyJava(name, repair) => {
                if repair && env.games.active().next().is_some() {
                    return Effect::toast(Kind::Warning, words::java_running());
                }
                let Some(dirs) = self.local().map(|l| l.dirs.clone()) else {
                    return Effect::none();
                };
                let shown = sanitize(&name);
                let title = words::checking(&shown);
                return Do::Start(Job::online(
                    title,
                    Changed::Library,
                    move |progress| async move {
                        let told = progress.clone();
                        let check = rmlib::core::java::verify_java(
                            &name,
                            &dirs.runtime,
                            repair,
                            None,
                            move |event| told.install(event),
                        );
                        let found = progress.bytes.track(check).await;
                        let found = found.map_err(|e| clean(&e.to_string()))?;
                        if found.missing.is_empty() && found.corrupt.is_empty() {
                            return Ok(format!("{shown}: {}", words::fine()));
                        }
                        let (missing, corrupt) = (found.missing.len(), found.corrupt.len());
                        Err(words::damaged(missing, corrupt, found.repaired))
                    },
                ))
                .into();
            }
            Message::AskRemoveJava(name) => {
                if env.games.active().next().is_some() {
                    return Effect::toast(Kind::Warning, words::java_running());
                }
                return Do::Confirm(Confirm {
                    title: words::remove_what(&sanitize(&name)),
                    text: words::remove_java_text().into(),
                    button: words::remove(),
                    danger: true,
                    word: None,
                    yes: Message::RemoveJava(name),
                })
                .into();
            }
            Message::RemoveJava(name) => {
                if env.games.active().next().is_some() {
                    return Effect::toast(Kind::Warning, words::java_running());
                }
                let Some(dirs) = self.local().map(|l| l.dirs.clone()) else {
                    return Effect::none();
                };
                let shown = sanitize(&name);
                let title = words::removing(&shown);
                let job = Job::files(title, Changed::Library, move || {
                    rmlib::core::java::remove_java_runtime(Some(&name), None, &dirs.runtime)
                        .map_err(|e| clean(&e))?;
                    Ok(words::removed(&shown))
                });
                return Do::Start(job).into();
            }
            Message::Close => self.open = None,
        }
        Effect::none()
    }

    fn key(&mut self, key: &Key, _: &Env) -> Effect<Message> {
        match key.as_ref() {
            Key::Character("/") => Do::Run(iced::widget::operation::focus(Id::new(FIND))).into(),
            _ => Effect::none(),
        }
    }

    fn header<'a>(&'a self, env: &'a Env) -> Header<'a, Message> {
        let ui = &env.ui;
        let primary = match self.tab {
            Tab::Minecraft => Some(
                text_button(ui, words::from_json())
                    .icon(Icon::File)
                    .on_press(Message::AskInstall(None)),
            ),
            Tab::Java => Some(
                text_button(ui, words::install_java())
                    .icon(Icon::Plus)
                    .primary()
                    .on_press(Message::AskJava),
            ),
            Tab::Loaders => None,
        };
        let mut actions: Vec<Element<'a, Message>> = primary.into_iter().map(Into::into).collect();
        let clean_page = Message::Go(Route::Section(Section::Clean));
        for (shape, word, message) in [
            (Icon::Copy, words::copy_json(), Message::Copy),
            (Icon::Refresh, words::reload(), Message::Reload),
            (Icon::Broom, words::free_space(), clean_page),
        ] {
            actions.push(icon_button(ui, shape, word, false, message));
        }
        let java = self.local().map(|l| l.java.len());
        let tabs = [
            (Tab::Minecraft, words::tabs()[0], None),
            (Tab::Loaders, words::tabs()[1], None),
            (Tab::Java, words::tabs()[2], java),
        ];
        Header {
            actions,
            tabs: Some(input::tabs(ui, tabs, self.tab, Message::Tab)),
            ..Header::new(Section::Versions.title())
        }
    }

    fn view<'a>(&'a self, env: &'a Env) -> Element<'a, Message> {
        let ui = &env.ui;
        let local = match &self.local {
            None => return feedback::loading_tiles(ui, 1, 7),
            Some(Err(e)) => {
                let again = text_button(ui, strings::try_again()).on_press(Message::Reload);
                return feedback::failed(ui, strings::library_failed(), e, vec![again.into()]);
            }
            Some(Ok(local)) => local,
        };
        let (dir, page) = match self.tab {
            Tab::Minecraft => (&local.dirs.versions, self.minecraft(env, local)),
            Tab::Loaders => (&local.dirs.versions, self.loaders(env, local)),
            Tab::Java => (&local.dirs.runtime, self.java(env, local)),
        };
        column![path::folder(ui, dir, Message::Path), page]
            .spacing(12)
            .into()
    }

    fn dialog<'a>(&'a self, env: &'a Env) -> Option<Dialog<'a, Message>> {
        let ui = &env.ui;
        let (title, body, action): (&str, Element<'a, Message>, _) = match self.open.as_ref()? {
            Open::Install(form) => {
                let json: Option<Element<'a, Message>> = form.id.is_none().then(|| {
                    let wrong = form.wrong.then_some(words::not_absolute());
                    let field = input::field(
                        ui,
                        "versions-json",
                        "~/Downloads/1.21.1.json",
                        &form.json,
                        form.wrong,
                        Message::Json,
                    )
                    .font(ui.fonts.mono);
                    let help = Some(words::json_help());
                    let field = path::with_browse(ui, field, Message::BrowseJson);
                    input::labelled(ui, words::json_path(), field, help, wrong)
                });
                let parts = [
                    words::client(),
                    words::libraries(),
                    words::assets(),
                    words::java_word(),
                ];
                let parts = parts.into_iter().enumerate().map(|(n, word)| {
                    check(ui, word, form.parts[n], move |on| Message::Part(n, on))
                });
                let body = column![
                    json,
                    row(parts).spacing(16).wrap(),
                    check(ui, words::soft(), form.soft, Message::Soft)
                ]
                .spacing(12);
                (
                    words::install(),
                    body.into(),
                    (words::install(), Message::Install),
                )
            }
            Open::Java(form) => {
                let by = [(false, words::by_number()), (true, words::by_version())];
                let by = by.map(|(v, w)| (v, Segment::Word(w)));
                let what: Element<'a, Message> = if form.by_version {
                    input::field(
                        ui,
                        "versions-java",
                        "1.21.1",
                        &form.version,
                        false,
                        Message::Version,
                    )
                    .into()
                } else {
                    select(ui, MAJORS.to_vec(), Some(form.major), Message::Major)
                };
                let providers = words::providers().to_vec();
                let provider = select(
                    ui,
                    providers,
                    Some(words::providers()[form.provider]),
                    |p| {
                        let at = words::providers().iter().position(|w| *w == p);
                        Message::Provider(at.unwrap_or(0))
                    },
                );
                let component = (!form.by_version).then(|| {
                    let field = input::field(
                        ui,
                        "versions-component",
                        "java-runtime-beta",
                        &form.component,
                        false,
                        Message::Component,
                    );
                    input::labelled(ui, words::component(), field, None, None)
                });
                let body = column![
                    segments(ui, by, form.by_version, Message::ByVersion),
                    what,
                    ui.text(words::provider()),
                    provider,
                    component
                ]
                .spacing(8);
                (
                    words::install_java(),
                    body.into(),
                    (words::install(), Message::InstallJava),
                )
            }
        };
        Some(Dialog {
            title: title.into(),
            body,
            buttons: vec![
                text_button(ui, strings::cancel())
                    .on_press(Message::Close)
                    .into(),
                text_button(ui, action.0)
                    .primary()
                    .on_press(action.1)
                    .into(),
            ],
            close: Message::Close,
            drawer: false,
        })
    }
}

impl Versions {
    fn minecraft<'a>(&'a self, env: &'a Env, local: &'a Local) -> Element<'a, Message> {
        let ui = &env.ui;
        let kinds = words::kinds().into_iter().enumerate();
        let kinds = kinds.map(|(n, w)| (n, Segment::Word(w)));
        let kinds = segments(ui, kinds, self.kind, Message::Kind);
        let find = input::search(ui, FIND, words::find(), &self.find, 240.0, Message::Find);
        let bar = row![kinds, space().width(Fill), find]
            .spacing(8)
            .align_y(Center);
        let remote: &[Listed] = match &self.remote {
            Some(Ok(list)) => list,
            _ => &[],
        };
        let note: Option<Element<'a, Message>> = match &self.remote {
            Some(Err(e)) => Some(
                ui.text(format!("{} {e}", words::no_list()))
                    .color(ui.c.warning.text)
                    .into(),
            ),
            None => Some(ui.muted(words::loading()).into()),
            Some(Ok(_)) => None,
        };
        let shown = self.shown();
        let count = PART + self.more;
        let total = shown.len();
        let rows = shown.into_iter().take(count).map(|id| {
            let listed = remote.iter().find(|v| v.id == id);
            let date = listed.and_then(|v| v.released.get(..10)).unwrap_or("");
            let chosen = self.chosen.as_ref() == Some(&id);
            let state = local
                .has(&id)
                .then(|| badge(ui, Some(ui.c.success), None, words::installed_word()));
            let content = row![
                ui.text(sanitize(&id)).font(ui.fonts.medium).width(Fill),
                ui.small(listed.map_or_else(String::new, |v| v.kind.clone()))
                    .color(ui.c.text_quiet)
                    .width(80),
                ui.small(date.to_string()).color(ui.c.text_quiet).width(88),
                container(row![state]).width(112)
            ]
            .spacing(12)
            .align_y(Center);
            let ground = chosen.then_some(ui.c.hover);
            surface(ui, content, ground, 0.0, Some(Message::Choose(id)))
                .padding([ui.size.row_y, 8.0])
                .into()
        });
        let table: Element<'a, Message> = if total == 0 {
            ui.muted(words::nothing()).into()
        } else {
            let more = (total > count).then(|| {
                text_button(ui, words::show_more())
                    .small()
                    .on_press(Message::More)
            });
            column![list(ui, rows), more].spacing(8).into()
        };
        let detail = self.detail(env, local, remote);
        let content: Element<'a, Message> = if ui.page_width() < 640.0 {
            column![detail, table].spacing(16).into()
        } else {
            row![container(table).width(Fill), container(detail).width(288)]
                .spacing(24)
                .into()
        };
        column![bar, note, content].spacing(12).into()
    }

    fn detail<'a>(
        &'a self,
        env: &'a Env,
        local: &'a Local,
        remote: &'a [Listed],
    ) -> Element<'a, Message> {
        let ui = &env.ui;
        let Some(id) = &self.chosen else {
            return ui.muted(words::choose()).into();
        };
        let listed = remote.iter().find(|v| v.id == *id);
        let here = local.installed.iter().find(|(i, _)| i == id);
        let mut facts: Vec<(&str, String)> = vec![("ID", sanitize(id))];
        if let Some(v) = listed {
            facts.extend([
                (words::type_word(), v.kind.clone()),
                (words::released(), v.released.clone()),
                (words::changed(), v.changed.clone()),
                (words::address(), v.url.clone()),
            ]);
        }
        if let Some(major) = self.needed {
            facts.push((words::java_word(), words::java(major)));
        }
        if let Some((_, loaders)) = here.filter(|(_, l)| !l.is_empty()) {
            facts.push((words::loaders(), loaders.join(", ")));
        }
        let users: Vec<String> = local.users(id).into_iter().map(sanitize).collect();
        if !users.is_empty() {
            facts.push((words::used_by_word(), users.join(", ")));
        }
        let facts = facts
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(name, value)| {
                row![
                    container(ui.text(name).color(ui.c.text_quiet)).width(112),
                    ui.text(value)
                        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                        .width(Fill)
                ]
                .spacing(8)
                .into()
            });
        let button = |word, message| Element::from(text_button(ui, word).small().on_press(message));
        let new = Message::Go(Route::InstanceOf(id.clone()));
        let mut buttons: Vec<Element<'a, Message>> = Vec::new();
        if here.is_some() {
            let main = text_button(ui, words::new_instance())
                .primary()
                .icon(Icon::Plus)
                .on_press(new);
            buttons.push(main.into());
        } else {
            let install = text_button(ui, words::install())
                .primary()
                .icon(Icon::Download)
                .on_press(Message::AskInstall(Some(id.clone())));
            buttons.push(install.into());
            buttons.push(button(words::new_instance(), new));
        }
        if here.is_some() {
            buttons.push(button(words::verify(), Message::Verify(id.clone(), false)));
            buttons.push(button(words::repair(), Message::Verify(id.clone(), true)));
            buttons.push(
                text_button(ui, words::remove())
                    .small()
                    .danger()
                    .on_press(Message::AskRemove(id.clone()))
                    .into(),
            );
        }
        column![
            ui.heading(sanitize(id), LG),
            column(facts).spacing(7),
            row(buttons).spacing(6).wrap(),
            here.map(|_| path::folder(ui, &local.dirs.versions.join(id), Message::Path))
        ]
        .spacing(12)
        .into()
    }

    fn loaders<'a>(&'a self, env: &'a Env, local: &'a Local) -> Element<'a, Message> {
        let ui = &env.ui;
        let kinds = ["Fabric", "Quilt", "NeoForge", "Forge", words::core()];
        let kinds = kinds.into_iter().enumerate();
        let kinds = kinds.map(|(n, w)| (n, Segment::Word(w)));
        let core = (self.loader == LOADERS.len())
            .then(|| select(ui, CORES.to_vec(), Some(self.core), Message::Core));
        let bar = row![
            segments(ui, kinds, self.loader, Message::Loader),
            core,
            space().width(Fill),
            switch(ui, words::stable(), self.stable, Message::Stable)
        ]
        .spacing(8)
        .align_y(Center);
        let games = self.releases().into_iter().take(PART).map(|id| {
            let chosen = self.game.as_ref() == Some(&id);
            let content = ui.text(sanitize(&id)).font(if chosen {
                ui.fonts.bold
            } else {
                ui.fonts.normal
            });
            let ground = chosen.then_some(ui.c.hover);
            surface(ui, content, ground, 0.0, Some(Message::Game(id)))
                .padding([ui.size.row_y, 8.0])
                .into()
        });
        let here = match (LOADERS.get(self.loader), &self.game) {
            (Some(loader), Some(game)) => releases(&local.dirs.versions, loader, game),
            _ => Vec::new(),
        };
        let builds: Element<'a, Message> = match &self.builds {
            None => ui.muted(words::loading()).into(),
            Some(Err(e)) => ui.text(e.as_str()).color(ui.c.error.text).into(),
            Some(Ok(all)) => {
                let shown = all.iter().filter(|(_, stable)| *stable || !self.stable);
                let rows: Vec<Element<'a, Message>> = shown
                    .take(PART)
                    .map(|(build, _)| {
                        let action: Option<Element<'a, Message>> = if here.contains(build) {
                            Some(badge(ui, Some(ui.c.success), None, words::installed_word()))
                        } else if self.loader < LOADERS.len() {
                            let install = Message::InstallLoader(build.clone());
                            Some(
                                text_button(ui, words::install())
                                    .small()
                                    .on_press(install)
                                    .into(),
                            )
                        } else {
                            None
                        };
                        container(
                            row![ui.text(sanitize(build)).width(Fill), action]
                                .spacing(8)
                                .align_y(Center),
                        )
                        .padding([ui.size.row_y, 8.0])
                        .into()
                    })
                    .collect();
                if rows.is_empty() {
                    ui.muted(words::no_builds()).into()
                } else {
                    list(ui, rows)
                }
            }
        };
        let note = (self.loader == LOADERS.len()).then(|| ui.muted(words::core_note()));
        column![
            bar,
            note,
            row![
                container(list(ui, games)).width(160),
                container(builds).width(Fill)
            ]
            .spacing(24)
        ]
        .spacing(12)
        .into()
    }

    fn java<'a>(&'a self, env: &'a Env, local: &'a Local) -> Element<'a, Message> {
        let ui = &env.ui;
        if local.java.is_empty() {
            let install = text_button(ui, words::install_java())
                .primary()
                .on_press(Message::AskJava);
            return feedback::empty(
                ui,
                block("unknown"),
                words::no_java(),
                words::no_java_text(),
                vec![install.into()],
            );
        }
        let rows = local.java.iter().map(|java| {
            let managed = java.kind == JavaKind::Managed;
            let name = column![
                ui.text(sanitize(&java.name)).font(ui.fonts.medium),
                ui.small(clean(&java.executable.display().to_string()))
                    .color(ui.c.text_muted)
                    .font(ui.fonts.mono)
            ]
            .width(Fill);
            let from = if managed {
                words::managed()
            } else {
                words::system()
            };
            let action = |shape, word, message| icon_button(ui, shape, word, true, message);
            let buttons = row![
                action(
                    Icon::Check,
                    words::verify(),
                    Message::VerifyJava(java.name.clone(), false)
                ),
                managed.then(|| action(
                    Icon::Refresh,
                    words::repair(),
                    Message::VerifyJava(java.name.clone(), true)
                )),
                managed.then(|| action(
                    Icon::Trash,
                    words::remove(),
                    Message::AskRemoveJava(java.name.clone())
                )),
                path::small(ui, Act::Show(java.executable.clone()), Message::Path),
            ]
            .spacing(4)
            .width(ui.size.control_small * 5.0 + 16.0);
            container(
                row![
                    name,
                    ui.text(clean(&java.version)).width(120),
                    ui.small(from).color(ui.c.text_quiet).width(96),
                    buttons
                ]
                .spacing(12)
                .align_y(Center),
            )
            .padding([ui.size.row_y, 8.0])
            .into()
        });
        let needs = local.needs.iter().map(|(id, major)| {
            container(row![
                ui.text(sanitize(id)).width(Fill),
                ui.text(words::java(*major))
            ])
            .padding([ui.size.row_y, 8.0])
            .into()
        });
        column![
            ui.heading(words::runtimes(), LG),
            list(ui, rows),
            ui.heading(words::needs(), LG),
            list(ui, needs)
        ]
        .spacing(12)
        .into()
    }
}

#[cfg(test)]
impl Versions {
    /// As if the list of Mojang had come.
    pub fn show(&mut self, list: Vec<(&str, &str, &str)>, env: &Env) {
        let listed = list.into_iter().map(|(id, kind, date)| Listed {
            id: id.into(),
            kind: kind.into(),
            released: date.into(),
            changed: date.into(),
            url: String::new(),
        });
        let _ = self.update(Message::Remote(Ok(Arc::new(listed.collect()))), env);
    }

    #[cfg(feature = "forge")]
    pub async fn listed(loader: &str, game: &str) -> Builds {
        let at = LOADERS.iter().position(|l| *l == loader).unwrap();
        loader_builds(at, ServerCore::Vanilla, game.into()).await
    }
}
