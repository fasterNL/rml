//! Instances, installed versions and game directories.

use std::path::{Path, PathBuf};

use rmlib::core::config::Paths;
use rmlib::extra::instances::{Instance, Instances};
use rmlib::extra::profiles::{default_account_at, instance_default_path, load_instance};
use serde_json::{Value, json};

use super::command::quoted;
use super::images::Source;
use super::text::clean;
use super::{Outcome, config, date, date_of, error, size, versions};
use crate::cli::commands::instance::playtime::duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TargetKind {
    #[default]
    Instance,
    Version,
    Directory,
}

/// What the other screens work on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    pub kind: TargetKind,
    /// Name of the instance, version, or the directory as shown.
    pub name: String,
    /// The game directory.
    pub dir: PathBuf,
    pub version: Option<String>,
    /// `fabric`, `quilt`, `neoforge` or `forge`.
    pub loader: Option<&'static str>,
    /// The directory has its launch settings in `rml.json`.
    pub saved: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LibraryRow {
    pub target: Target,
    pub pack: String,
    /// How many files of the modpack are still to be downloaded in a browser.
    pub waits: usize,
    /// The settings cannot be read.
    pub broken: bool,
    /// Time played, for the row.
    pub played: String,
    pub details: Vec<(&'static str, String)>,
    /// How often it was started lately: the higher, the earlier in the list.
    pub recent: u64,
    /// Seconds played, and when it was last started, in seconds since 1970.
    pub seconds: u64,
    pub last_played: Option<u64>,
    /// What the form of `instance edit` starts with.
    pub settings: Vec<(&'static str, String)>,
    pub icon: Option<Source>,
}

/// The directories the user added, and the usual one if it was taken out.
const FILE: &str = "tui.json";

fn stored() -> Value {
    config::read(FILE)
}

fn listed(value: &Value, key: &str) -> Vec<PathBuf> {
    let list = value[key].as_array().into_iter().flatten();
    list.filter_map(|v| v.as_str()).map(PathBuf::from).collect()
}

fn store(added: &[PathBuf], hidden: &[PathBuf]) -> Outcome<()> {
    config::update(FILE, |value| {
        value["directories"] = json!(added);
        value["hidden"] = json!(hidden);
    })
}

pub fn add(dir: &Path) -> Outcome<String> {
    if !dir.is_dir() {
        return Err(clean(&format!("{} is not a directory", dir.display())));
    }
    let value = stored();
    let (mut added, mut hidden) = (listed(&value, "directories"), listed(&value, "hidden"));
    hidden.retain(|d| d != dir);
    if !added.iter().any(|d| d == dir) {
        added.push(dir.to_path_buf());
    }
    store(&added, &hidden)?;
    Ok(clean(&format!("added {}", dir.display())))
}

pub fn forget(dir: &Path) -> Outcome<String> {
    let value = stored();
    let (mut added, mut hidden) = (listed(&value, "directories"), listed(&value, "hidden"));
    added.retain(|d| d != dir);
    if dir == usual() && !hidden.iter().any(|d| d == dir) {
        hidden.push(dir.to_path_buf());
    }
    store(&added, &hidden)?;
    Ok(clean(&format!(
        "{} is no longer listed; its files stay",
        dir.display()
    )))
}

/// Where Minecraft plays without an instance.
pub fn usual() -> PathBuf {
    musutils::fs::expand("~/.minecraft")
}

/// `path` with the home directory as `~`.
pub fn short(path: &Path) -> String {
    let home = musutils::fs::expand("~");
    match path.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

fn icon(dir: &Path) -> Option<Source> {
    let file = dir.join("icon.png");
    file.is_file().then_some(Source::File(file))
}

/// How many files to look at for the size of a directory.
const COUNTED: usize = 50_000;

/// The size of everything in `dir`; links are not followed.
fn weight(dir: &Path) -> String {
    let (mut bytes, mut files) = (0, 0);
    let mut left = vec![dir.to_path_buf()];
    while let Some(dir) = left.pop() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(data) = entry.metadata() else { continue };
            files += 1;
            if files > COUNTED {
                return format!("more than {}", size(bytes));
            }
            if data.is_dir() {
                left.push(entry.path());
            } else {
                bytes += data.len();
            }
        }
    }
    size(bytes)
}

/// What is in a game directory: only what there is.
fn contents(dir: &Path) -> Vec<(&'static str, String)> {
    let list = |inside: &str| -> Vec<(String, PathBuf)> {
        let entries = std::fs::read_dir(dir.join(inside)).into_iter().flatten();
        let named = |e: std::fs::DirEntry| (e.file_name().to_string_lossy().into(), e.path());
        let mut found: Vec<_> = entries.flatten().map(named).collect();
        found.retain(|(name, _): &(String, _)| !name.starts_with('.'));
        found.sort();
        found
    };
    let mut facts = Vec::new();
    let mods = list("mods");
    let ending = |end: &str| mods.iter().filter(|m| m.0.ends_with(end)).count();
    match (ending(".jar"), ending(".jar.disabled")) {
        (0, 0) => {}
        (on, 0) => facts.push(("Mods", on.to_string())),
        (on, off) => facts.push(("Mods", format!("{on} on, {off} off"))),
    }
    for (label, inside) in [("Packs", "resourcepacks"), ("Shaders", "shaderpacks")] {
        let is_pack = |(name, path): &&(String, PathBuf)| name.ends_with(".zip") || path.is_dir();
        let packs = list(inside).iter().filter(is_pack).count();
        if packs > 0 {
            facts.push((label, packs.to_string()));
        }
    }
    let mut worlds = list("saves");
    worlds.retain(|w| w.1.join("level.dat").is_file());
    if !worlds.is_empty() {
        let names: Vec<&str> = worlds.iter().take(3).map(|w| w.0.as_str()).collect();
        let more = worlds.len() - names.len();
        let more = if more > 0 {
            format!(" and {more} more")
        } else {
            String::new()
        };
        facts.push((
            "Worlds",
            format!("{}: {}{more}", worlds.len(), names.join(", ")),
        ));
    }
    let shots = list("screenshots");
    if !shots.is_empty() {
        facts.push(("Screenshots", shots.len().to_string()));
    }
    let mut crashes = list("crash-reports");
    crashes.retain(|c| c.0.ends_with(".txt"));
    let last = crashes
        .iter()
        .filter_map(|c| c.1.metadata().ok()?.modified().ok())
        .max();
    if let Some(last) = last {
        let last = date_of(last);
        facts.push(("Crashes", format!("{}, last {last} UTC", crashes.len())));
    }
    if dir.is_dir() {
        facts.push(("Size", weight(dir)));
    }
    facts
}

/// The settings by the arguments of `instance edit`, as they are typed in its form.
fn edit_settings(instances: &Instances, instance: &Instance) -> Vec<(&'static str, String)> {
    let config = &instance.config;
    let account = if config.profile.unwrap_or(false) {
        "profile"
    } else {
        "username"
    };
    let stored = instances
        .launch_settings(&instance.name)
        .unwrap_or_default();
    let env: Vec<String> = stored
        .env
        .iter()
        .map(|(name, value)| quoted(&format!("{name}={value}")))
        .collect();
    let keep = instances.world_backup_keep(&instance.name).ok().flatten();
    let path = |path: &Option<PathBuf>| path.as_ref().map(|p| p.display().to_string());
    [
        ("version_id", config.version_id.clone()),
        ("fabric", config.fabric.clone()),
        ("quilt", config.quilt.clone()),
        ("neoforge", config.neoforge.clone()),
        ("forge", config.forge.clone()),
        ("ram", config.ram.clone()),
        ("java", path(&config.java)),
        (account, config.username.clone()),
        ("ely", config.ely.filter(|on| *on).map(|_| "true".into())),
        ("jvm_args", config.jvm_args.clone()),
        ("game_args", config.game_args.clone()),
        ("backup_worlds", keep.map(|keep| keep.to_string())),
        ("wrapper", stored.wrapper),
        ("env", (!env.is_empty()).then(|| env.join(" "))),
        (
            "window",
            stored.window.map(|w| format!("{}x{}", w.width, w.height)),
        ),
        (
            "betafix",
            config.betafix.filter(|on| *on).map(|_| "true".into()),
        ),
        ("spawn_path", path(&config.spawn_path)),
        ("versions", path(&config.versions)),
        ("assets", path(&config.assets)),
        ("libs", path(&config.libs)),
        ("auth_path", path(&config.auth_path)),
        ("icon", instances.icon(&instance.name).ok().flatten()),
    ]
    .into_iter()
    .filter_map(|(id, value)| Some((id, value?)))
    .collect()
}

fn loader_id(instance: &Instance) -> Option<&'static str> {
    instance.loader().map(|(loader, _)| loader.id())
}

fn instance_row(instances: &Instances, instance: &Instance, only: bool) -> LibraryRow {
    let config = &instance.config;
    let version = config.version_id.clone();
    let pack = instance
        .pack
        .as_ref()
        .map(|p| clean(format!("{} {}", p.name, p.version).trim()))
        .unwrap_or_default();
    let mut details = vec![
        ("Minecraft", version.clone().unwrap_or_default()),
        (
            "Loader",
            match instance.loader() {
                Some((loader, release)) => format!("{loader} {release}"),
                None => "none".into(),
            },
        ),
    ];
    if !pack.is_empty() {
        details.push(("Pack", pack.clone()));
    }
    let waits = instances.awaited_files(&instance.name).len();
    if waits > 0 {
        let text = format!("{waits} for a browser; repairing the modpack finds them");
        details.push(("Unfinished", text));
    }
    let mut played_as = config.clone();
    // An unreadable file stops the launch, which then says why
    let auth = config.resolved_in(&instance.dir).auth_path;
    // Tests look at their instances and nothing of the user
    if (!only || auth.is_some())
        && let Ok(Some(account)) = default_account_at(auth.as_deref())
    {
        played_as.apply_default_account(&account);
    }
    let mut account = match (&played_as.username, played_as.profile.unwrap_or(false)) {
        (Some(name), true) => format!("saved account {}", clean(name)),
        (Some(name), false) => format!("offline, {}", clean(name)),
        (None, _) => "offline".into(),
    };
    if config.username.is_none() && played_as.username.is_some() {
        account.push_str(" (default)");
    }
    details.push(("Account", account));
    if config.ely.unwrap_or(false) {
        details.push(("Ely.by", "on".into()));
    }
    let (mut played, mut recent) = (String::new(), 0);
    let (mut seconds, mut last_played) = (0, None);
    match instances.playtime(&instance.name) {
        Ok(time) if time.launches > 0 => {
            played = duration(time.total_seconds);
            recent = time.recent;
            (seconds, last_played) = (time.total_seconds, time.last_played);
            details.push(("Playtime", format!("{played} ({} launches)", time.launches)));
            details.push(("Last", duration(time.last_session_seconds)));
            if let Some(at) = time.last_played {
                details.push(("Played", format!("{} UTC", date(at))));
            }
        }
        Ok(_) => details.push(("Playtime", "never played".into())),
        Err(e) => details.push(("Playtime", e.to_string())),
    }
    details.extend(contents(&instance.dir));
    details.push(("Folder", short(&instance.dir)));
    let java = config.java.as_ref().map(|j| j.display().to_string());
    let ram = config.ram.clone().unwrap_or_else(|| "default".into());
    let java = java.unwrap_or_else(|| "default".into());
    for (label, value) in [
        ("Memory", Some(ram)),
        ("Java", Some(java)),
        ("JVM args", config.jvm_args.clone()),
        ("Game args", config.game_args.clone()),
    ] {
        details.extend(value.map(|value| (label, value)));
    }
    match instances.launch_settings(&instance.name) {
        Ok(settings) => {
            if let Some(wrapper) = &settings.wrapper {
                details.push(("Wrapper", wrapper.clone()));
            }
            // Names only: a value may be a secret
            if !settings.env.is_empty() {
                let names: Vec<&str> = settings.env.keys().map(String::as_str).collect();
                details.push(("Env", names.join(", ")));
            }
            if let Some(size) = settings.window {
                details.push(("Window", format!("{}x{}", size.width, size.height)));
            }
        }
        Err(e) => details.push(("Problem", e.to_string())),
    }
    if let Ok(Some(keep)) = instances.world_backup_keep(&instance.name) {
        details.push(("Backups", format!("worlds before launch, {keep} kept")));
    }
    if config.betafix.unwrap_or(false) {
        details.push(("Betafix", "on".into()));
    }
    let own = config.resolved_in(&instance.dir);
    for (label, path) in [
        ("Runs in", own.spawn_path.filter(|p| *p != instance.dir)),
        ("Versions", own.versions),
        ("Assets", own.assets),
        ("Libraries", own.libs),
        ("Accounts", own.auth_path),
    ] {
        details.extend(path.map(|path| (label, short(&path))));
    }
    LibraryRow {
        target: Target {
            kind: TargetKind::Instance,
            name: instance.name.clone(),
            dir: instance.dir.clone(),
            version,
            loader: loader_id(instance),
            saved: true,
        },
        pack,
        waits,
        broken: false,
        played,
        recent,
        seconds,
        last_played,
        settings: edit_settings(instances, instance),
        details: cleaned(details),
        icon: instances
            .icon_path(&instance.name)
            .ok()
            .flatten()
            .map(Source::File),
    }
}

fn cleaned(details: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    let safe = |(label, value): (&'static str, String)| (label, clean(&value));
    details.into_iter().map(safe).collect()
}

fn directory_row(dir: PathBuf) -> LibraryRow {
    let file = instance_default_path(&dir);
    let settings = file.is_file().then(|| load_instance(&file));
    let mut details = vec![("Folder", short(&dir))];
    let mut target = Target {
        kind: TargetKind::Directory,
        name: clean(&short(&dir)),
        dir: dir.clone(),
        ..Target::default()
    };
    match settings {
        Some(Ok(config)) => {
            target.saved = true;
            target.loader = match (
                &config.fabric,
                &config.quilt,
                &config.neoforge,
                &config.forge,
            ) {
                (Some(_), ..) => Some("fabric"),
                (_, Some(_), ..) => Some("quilt"),
                (.., Some(_), _) => Some("neoforge"),
                (.., Some(_)) => Some("forge"),
                _ => None,
            };
            target.version = config.version_id;
            let version = target.version.clone().unwrap_or_default();
            details.insert(0, ("Minecraft", version));
            details.push(("Settings", "rml.json".into()));
        }
        Some(Err(e)) => details.push(("Problem", e.to_string())),
        None => details.push(("Settings", "none: o chooses what to run".into())),
    }
    details.extend(contents(&dir));
    if !dir.is_dir() {
        details.push(("Problem", "the directory is not there".into()));
    }
    LibraryRow {
        broken: !dir.is_dir(),
        icon: icon(&dir),
        settings: Vec::new(),
        details: cleaned(details),
        target,
        ..LibraryRow::default()
    }
}

fn version_row(versions: &Path, id: String) -> LibraryRow {
    // Where `rml run VERSION` plays
    let dir = usual();
    let loaders = versions::installed_loaders(versions, &id);
    let mut details = vec![("Minecraft", id.clone())];
    if !loaders.is_empty() {
        details.push(("Loaders", loaders.join(", ")));
    }
    details.push(("Game files", short(&dir)));
    details.push(("Installed in", short(&versions.join(&id))));
    LibraryRow {
        target: Target {
            kind: TargetKind::Version,
            name: id.clone(),
            dir,
            version: Some(id),
            ..Target::default()
        },
        settings: Vec::new(),
        details: cleaned(details),
        ..LibraryRow::default()
    }
}

pub fn rows(
    instances: &Instances,
    session: Vec<PathBuf>,
    only_instances: bool,
) -> Outcome<Vec<LibraryRow>> {
    let names = instances.names().map_err(error)?;
    let mut rows: Vec<LibraryRow> = names
        .into_iter()
        .map(|name| match instances.get(&name) {
            Ok(instance) => instance_row(instances, &instance, only_instances),
            // Listed all the same, so it can be seen and deleted
            Err(e) => LibraryRow {
                broken: true,
                settings: Vec::new(),
                details: vec![("Problem", error(e))],
                target: Target {
                    dir: instances.root().join(&name),
                    name,
                    ..Target::default()
                },
                ..LibraryRow::default()
            },
        })
        .collect();
    // What is played the most lately comes first; the rest stays by name
    rows.sort_by_key(|row| std::cmp::Reverse(row.recent));
    if only_instances {
        return Ok(rows);
    }
    let stored = stored();
    let mut directories = listed(&stored, "directories");
    let usual = usual();
    if usual.is_dir() && !listed(&stored, "hidden").contains(&usual) {
        directories.insert(0, usual);
    }
    directories.extend(session);
    let mut seen = Vec::new();
    for dir in directories {
        if !seen.contains(&dir) {
            seen.push(dir.clone());
            rows.push(directory_row(dir));
        }
    }
    let versions = Paths::load().map_err(error)?.versions_pathbuf();
    let installed = versions::installed(&versions);
    rows.extend(installed.into_iter().map(|id| version_row(&versions, id)));
    Ok(rows)
}
