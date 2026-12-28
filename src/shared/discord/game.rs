//! The card of one game, from its installation to its end.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rmlib::core::config::get_versions_path;
use rmlib::core::run::{LaunchOptions, ServerAddress};
use rmlib::core::version::install::{InstallEvent, InstallStage};
use rmlib::extra::discord::{Foreground, GameState, GameTracker, LogTail, Players, Presence, idle};
use rmlib::extra::instances::{Instance, Loader, PlayEvent};
use rmlib::extra::profiles::{DEFAULT_USERNAME, InstanceConfig, default_account_at};
use rmlib::extra::resman::worlds::Worlds;
use serde_json::Value;
use tokio::sync::Notify;

use super::card::{Action, Card, Facts, card};
use super::settings::{Opens, Picture, Settings, State};
use super::turn::{Turn, interface_waits, since};
use super::{lookup, names, presence};

/// A Discord that hangs must not hold up the end of rml.
const GOODBYE: Duration = Duration::from_millis(500);
/// For the interface to put its card up before that of the game goes.
const HANDOVER: Duration = Duration::from_secs(1);
/// Without a Discord the card never is up.
const TURN: Duration = Duration::from_secs(10);
/// Of the log, if rml does not see the output.
const READ: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_secs(1);
const LOOK: Duration = Duration::from_secs(5);
const ASK_PLAYERS: Duration = Duration::from_secs(60);
/// A game that never says so has loaded by then.
const LONGEST_LOADING: Duration = Duration::from_secs(5 * 60);
/// Old versions do not tell which world is open.
const WORLD_TRIES: u32 = 5;

pub struct Game(Arc<Live>);

struct Live {
    presence: Presence,
    played: Mutex<Played>,
    changed: Notify,
}

pub(super) struct Played {
    pub settings: Settings,
    pub tracker: GameTracker,
    pub facts: Facts,
    dir: Option<PathBuf>,
    auth: Option<PathBuf>,
    project: Option<String>,
    offline: bool,
    loading: Instant,
    pub away: bool,
    pub tabbed_out: bool,
    turn: Option<Turn>,
    ended: bool,
}

pub(super) fn account(config: &InstanceConfig) -> String {
    let name = config.username.clone().or_else(|| {
        let account = default_account_at(config.auth_path.as_deref()).ok()??;
        Some(account.username().to_string())
    });
    name.unwrap_or_else(|| DEFAULT_USERNAME.into())
}

fn loader_of(options: &LaunchOptions) -> Option<Loader> {
    Loader::ALL.into_iter().find(|loader| match loader {
        Loader::Fabric => options.fabric_version.is_some(),
        Loader::Quilt => options.quilt_version.is_some(),
        Loader::NeoForge => options.neoforge_version.is_some(),
        Loader::Forge => options.forge_version.is_some(),
    })
}

fn version_file(versions: &str, version: &str) -> PathBuf {
    let file = format!("{version}.json");
    musutils::fs::expand(versions).join(version).join(file)
}

/// Mojang counts release candidates and the like as snapshots too.
fn is_snapshot(version_file: &Path) -> bool {
    let read = std::fs::read(version_file).ok();
    let version: Option<Value> = read.and_then(|text| serde_json::from_slice(&text).ok());
    version.is_some_and(|version| version["type"] == "snapshot")
}

fn runs_snapshot(options: &LaunchOptions) -> bool {
    is_snapshot(&match &options.version_json {
        Some(file) => musutils::fs::expand(file),
        None => version_file(&options.versions_path, &options.version_id),
    })
}

fn count_mods(dir: &Path) -> usize {
    let files = std::fs::read_dir(dir.join("mods")).into_iter().flatten();
    let names = files.flatten().map(|file| file.file_name());
    let is_mod = |name: &std::ffi::OsString| name.to_string_lossy().ends_with(".jar");
    names.filter(is_mod).count()
}

fn stage_name(stage: InstallStage) -> &'static str {
    match stage {
        InstallStage::Resolve => "Version",
        InstallStage::Client => "Client",
        InstallStage::Libraries => "Libraries",
        InstallStage::Natives => "Native libraries",
        InstallStage::Assets => "Assets",
        InstallStage::Java => "Java",
    }
}

fn percent(done: usize, total: usize) -> Option<u8> {
    u8::try_from((done.min(total) * 100).checked_div(total)?).ok()
}

impl Played {
    pub fn new(settings: Settings, facts: Facts) -> Self {
        Self {
            settings,
            tracker: GameTracker::new(),
            facts,
            dir: None,
            auth: None,
            project: None,
            offline: false,
            loading: Instant::now(),
            away: false,
            tabbed_out: false,
            turn: None,
            ended: false,
        }
    }

    fn state(&self) -> Option<State> {
        Some(match self.tracker.state() {
            GameState::Installing => State::Install,
            GameState::Loading | GameState::Menu | GameState::Singleplayer => State::Singleplayer,
            GameState::Multiplayer { .. } => State::Multiplayer,
            _ => return None,
        })
    }

    fn action(&self) -> Action {
        match self.tracker.state() {
            _ if self.away => Action::Away,
            GameState::Loading if self.loading.elapsed() < LONGEST_LOADING => Action::Loading,
            GameState::Menu => Action::Menu,
            _ if self.tabbed_out => Action::TabbedOut,
            _ => Action::Playing,
        }
    }

    pub fn card(&mut self) -> Option<Card> {
        self.facts.action = self.action();
        card(&self.settings, self.state()?, &self.facts)
    }

    /// Returns whether the state changed.
    pub fn line(&mut self, line: &str) -> bool {
        if !self.tracker.line(line) {
            return false;
        }
        self.facts.server = match self.tracker.state() {
            GameState::Multiplayer { address } => Some(address.clone()),
            _ => None,
        };
        self.facts.server_name = None;
        self.facts.players = None;
        self.facts.world = None;
        true
    }

    fn installing(&mut self, stage: &str, percent: Option<u8>) -> bool {
        let changed = self.facts.stage != stage || self.facts.percent != percent;
        self.facts.stage = stage.to_string();
        self.facts.percent = percent;
        changed
    }

    pub fn event(&mut self, event: &PlayEvent) -> bool {
        let (stage, percent) = match event {
            PlayEvent::ResolvingLoader(loader) => (loader.to_string(), None),
            PlayEvent::InstallingMinecraft { version } => (format!("Minecraft {version}"), None),
            PlayEvent::InstallingLoader { loader, version } => {
                (format!("{loader} {version}"), None)
            }
            PlayEvent::InstallingJava { major } => (format!("Java {major}"), None),
            PlayEvent::Install(InstallEvent::Stage { stage }) => (stage_name(*stage).into(), None),
            PlayEvent::Install(InstallEvent::Progress {
                stage, done, total, ..
            }) => (stage_name(*stage).into(), percent(*done, *total)),
            _ => return false,
        };
        self.tracker.event(event) | self.installing(&stage, percent)
    }
}

impl Game {
    fn start(played: Played) -> Option<Self> {
        if !played.settings.enabled {
            return None;
        }
        let live = Arc::new(Live {
            presence: presence()?,
            played: Mutex::new(played),
            changed: Notify::new(),
        });
        live.show();
        let watched = Arc::clone(&live);
        // Without it the card only follows the log
        let _ = std::thread::Builder::new()
            .name("discord-game".into())
            .spawn(move || watch(&watched));
        Some(Self(live))
    }

    fn facts(name: &str, version: &str, loader: Option<Loader>, account: String) -> Facts {
        Facts {
            instance: name.to_string(),
            version: version.to_string(),
            loader,
            account,
            since: Some(since()),
            ..Facts::default()
        }
    }

    pub fn of_instance(
        instance: &Instance,
        overrides: &InstanceConfig,
        offline: bool,
    ) -> Option<Self> {
        let mut config = overrides.clone();
        config.merge_missing_from(&instance.config);
        let version = config.version_id.as_deref().unwrap_or_default();
        let loader = instance.loader().map(|(loader, _)| loader);
        let mut facts = Self::facts(&instance.name, version, loader, account(&config));
        // The instance may have a folder of its own: `started` knows
        facts.snapshot = get_versions_path()
            .is_ok_and(|versions| is_snapshot(&version_file(&versions, version)));
        let mut played = Played::new(Settings::read(), facts);
        played.dir = Some(instance.dir.clone());
        played.auth = config.auth_path.map(musutils::fs::expand);
        played.offline = offline;
        Self::start(played)
    }

    pub fn of_version(options: &LaunchOptions) -> Option<Self> {
        let account = options.username.clone();
        let mut facts = Self::facts("", &options.version_id, loader_of(options), account);
        facts.snapshot = runs_snapshot(options);
        let mut played = Played::new(Settings::read(), facts);
        played.dir = Some(musutils::fs::expand(&options.game_path));
        Self::start(played)
    }

    pub fn of_installation(version: Option<&str>) -> Option<Self> {
        let account = account(&InstanceConfig::default());
        let facts = Self::facts("", version.unwrap_or_default(), None, account);
        let mut played = Played::new(Settings::read(), facts);
        played.tracker.installing();
        Self::start(played)
    }

    /// `project` is a slug or an id on Modrinth.
    #[cfg(feature = "modrinth")]
    pub fn of_pack(
        instances: &rmlib::extra::instances::Instances,
        archive: &Path,
        name: Option<&str>,
        project: Option<&str>,
    ) -> Option<Self> {
        let settings = Settings::read();
        if !settings.enabled {
            return None;
        }
        let pack = instances.preview_mrpack(archive).ok()?;
        let loader = pack.loader.as_ref().map(|(loader, _)| *loader);
        let name = name.unwrap_or(&pack.name);
        let account = account(&InstanceConfig::default());
        let facts = Self::facts(name, &pack.minecraft, loader, account);
        let mut played = Played::new(settings, facts);
        played.project = project.map(str::to_string);
        played.tracker.installing();
        Self::start(played)
    }

    fn change(&self, change: impl FnOnce(&mut Played) -> bool) {
        let changed = change(&mut self.0.lock());
        if changed {
            self.0.show();
        }
    }

    pub fn event(&self, event: &PlayEvent) {
        self.change(|played| played.event(event));
    }

    #[cfg(feature = "modrinth")]
    pub fn progress(&self, done: usize, total: usize) {
        self.change(|played| played.installing("Files", percent(done, total)));
    }

    pub fn started(&self, options: &LaunchOptions) {
        self.change(|played| {
            played.facts.version.clone_from(&options.version_id);
            played.facts.snapshot = runs_snapshot(options);
            played.facts.loader = loader_of(options);
            played.facts.account.clone_from(&options.username);
            played.dir = Some(musutils::fs::expand(&options.game_path));
            played.loading = Instant::now();
            played.tracker.started();
            true
        });
    }

    pub fn line(&self, line: &str) {
        self.change(|played| {
            let changed = played.line(line);
            if changed {
                self.0.changed.notify_one();
            }
            changed
        });
    }

    /// Waits for `game`, whose output goes past rml, and follows its log in `dir`.
    pub async fn beside<T>(&self, game: impl Future<Output = T>, dir: &Path) -> T {
        let mut log = LogTail::new(dir);
        let mut look = tokio::time::interval(READ);
        tokio::pin!(game);
        loop {
            tokio::select! {
                result = &mut game => return result,
                _ = look.tick() => {
                    for line in log.read() {
                        self.line(&line);
                    }
                }
            }
        }
    }

    pub fn close(&self) {
        let shown = self.0.presence.is_shown();
        let returns = {
            let mut played = self.0.lock();
            played.ended = true;
            let returns = played.settings.is_on(State::Launcher) && interface_waits();
            played.turn.take().is_some() && returns
        };
        self.0.changed.notify_one();
        if returns && shown {
            std::thread::sleep(HANDOVER);
        }
        self.0.presence.close(GOODBYE);
    }

    /// For an interface, which does not wait for it.
    #[cfg(any(feature = "tui", feature = "gui"))]
    pub fn close_later(self, after: Duration) {
        std::thread::spawn(move || {
            std::thread::sleep(after);
            self.close();
        });
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        self.0.lock().ended = true;
        self.0.changed.notify_one();
    }
}

impl Live {
    fn lock(&self) -> MutexGuard<'_, Played> {
        self.played.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn show(&self) {
        // Set under the lock, or an older card could come last
        let mut played = self.lock();
        if !played.ended {
            let card = played.card();
            self.presence.set(card.map(Card::activity));
        }
    }
}

/// What the log does not tell, on a thread of its own: nothing here holds the game up.
fn watch(live: &Arc<Live>) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    if let Ok(runtime) = runtime {
        runtime.block_on(follow(live));
        // A slow site is not waited for
        runtime.shutdown_background();
    }
}

async fn follow(live: &Arc<Live>) {
    let start = Instant::now();
    let mut foreground = Foreground::new();
    let mut looked: Option<Instant> = None;
    let mut counted = None;
    let mut asked = Asked::default();
    let mut tries = WORLD_TRIES;
    loop {
        let moved = tokio::time::timeout(TICK, live.changed.notified()).await;
        let moved = moved.is_ok();
        if moved {
            tries = WORLD_TRIES;
        }
        {
            let mut played = live.lock();
            if played.ended {
                return;
            }
            let up = live.presence.is_shown() || start.elapsed() > TURN;
            if played.turn.is_none() && (up || played.card().is_none()) {
                played.turn = Turn::take();
            }
        }
        if !moved && looked.is_some_and(|at| at.elapsed() < LOOK) {
            continue;
        }
        looked = Some(Instant::now());

        let settings = Settings::read();
        let (state, dir, world, named) = {
            let played = live.lock();
            let state = played.tracker.state().clone();
            let (world, named) = (&played.facts.world, &played.facts.server_name);
            (state, played.dir.clone(), world.is_none(), named.is_some())
        };
        let limit = Duration::from_secs(u64::from(settings.idle) * 60);
        let away = !limit.is_zero() && idle().is_some_and(|idle| idle >= limit);
        let tabbed_out =
            settings.any(|look| look.asks_for("action")) && foreground.is_ours() == Some(false);
        // They are read when the game starts
        if counted.is_none() && state != GameState::Installing {
            counted = dir.as_deref().map(count_mods);
        }
        let mut opened = None;
        if state == GameState::Singleplayer && world && tries > 0 {
            tries -= 1;
            opened = dir.as_deref().and_then(|dir| Worlds::at(dir).opened());
        }
        let mut name = None;
        // The card that takes the place has it as the world
        let shown = match settings.shown_as(State::Multiplayer) {
            Some(State::Multiplayer) => Some((State::Multiplayer, "server_name")),
            Some(State::Singleplayer) => Some((State::Singleplayer, "world")),
            _ => None,
        };
        let asked_for = shown.is_some_and(|(state, value)| settings.look(state).asks_for(value));
        if let GameState::Multiplayer { address } = &state
            && !named
            && tries > 0
            && asked_for
        {
            tries -= 1;
            name = dir.as_deref().map(|dir| names::name_of(dir, address));
        }
        {
            let mut played = live.lock();
            played.settings = settings;
            played.away = away;
            played.tabbed_out = tabbed_out;
            played.facts.mods = counted.filter(|_| played.facts.loader.is_some());
            // Not if it was left while we looked
            if *played.tracker.state() == state {
                let facts = &mut played.facts;
                facts.world = opened.or(facts.world.take());
                facts.server_name = name.or(facts.server_name.take());
            }
            asked.ask(live, &played);
        }
        live.show();
    }
}

/// What was asked for already.
#[derive(Default)]
struct Asked {
    pack: bool,
    profile: bool,
    players: Option<(ServerAddress, Instant)>,
}

impl Asked {
    fn ask(&mut self, live: &Arc<Live>, played: &Played) {
        if played.offline {
            return;
        }
        let settings = &played.settings;
        let pack = settings.any(|look| {
            look.has_picture(&Picture::Cover)
                || look.opens(&Opens::ModpackOrRml)
                || look.opens(&Opens::Modpack)
        });
        if pack && !self.pack && !played.facts.instance.is_empty() {
            self.pack = true;
            let (name, project) = (played.facts.instance.clone(), played.project.clone());
            answer(live, async move {
                let pack = lookup::pack(&name, project.as_deref()).await?;
                Some(move |facts: &mut Facts| facts.pack = Some(pack))
            });
        }
        let profile = settings.any(|look| look.opens(&Opens::Profile)) && !settings.hide_nick;
        if profile && !self.profile {
            self.profile = true;
            let (auth, account) = (played.auth.clone(), played.facts.account.clone());
            answer(live, async move {
                let id = lookup::profile(auth.as_deref(), &account).await?;
                Some(move |facts: &mut Facts| facts.profile = Some(id))
            });
        }
        // Not for a card that stands in and does not show them
        let look = settings.look(State::Multiplayer);
        let players = settings.is_on(State::Multiplayer)
            && (look.asks_for("players") || look.asks_for("max"));
        if let Some(server) = played.facts.server.clone().filter(|_| players) {
            let known = self.players.as_ref();
            if known.is_some_and(|(of, at)| *of == server && at.elapsed() < ASK_PLAYERS) {
                return;
            }
            self.players = Some((server.clone(), Instant::now()));
            answer(live, async move {
                let players = Players::of(&server).await;
                let players = players.map(|players| (players.online, players.max));
                Some(move |facts: &mut Facts| {
                    if facts.server.as_ref() == Some(&server) {
                        facts.players = players;
                    }
                })
            });
        }
    }
}

fn answer<F: FnOnce(&mut Facts) + Send>(
    live: &Arc<Live>,
    question: impl Future<Output = Option<F>> + Send + 'static,
) {
    let live = Arc::clone(live);
    tokio::spawn(async move {
        if let Some(take) = question.await {
            take(&mut live.lock().facts);
            live.show();
        }
    });
}
