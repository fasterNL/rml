//! Instances, installed versions and game directories.

use std::path::{Path, PathBuf};

use rmlib::core::config::Paths;
use rmlib::extra::instances::{Instance, Instances};
use rmlib::extra::profiles::{instance_default_path, load_instance};
use serde_json::{Value, json};

use super::super::app::{LibraryRow, Outcome, Target, TargetKind};
use super::super::images::Source;
use super::super::text::clean;
use super::instances::loader_id;
use super::{date, error, versions};
use crate::cli::commands::instance::playtime::duration;

/// The directories the user added, and the usual one if it was taken out.
const FILE: &str = "tui.json";

fn stored() -> Value {
    let path = musutils::fs::config::config_path("rml", FILE);
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

fn listed(value: &Value, key: &str) -> Vec<PathBuf> {
    let list = value[key].as_array().into_iter().flatten();
    list.filter_map(|v| v.as_str()).map(PathBuf::from).collect()
}

fn store(added: &[PathBuf], hidden: &[PathBuf]) -> Outcome<()> {
    let mut value = stored();
    value["directories"] = json!(added);
    value["hidden"] = json!(hidden);
    let path = musutils::fs::config::config_path("rml", FILE);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(error)?;
    }
    let text = serde_json::to_vec_pretty(&value).map_err(error)?;
    musutils::fs::write_atomic(path, text).map_err(error)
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

fn usual() -> PathBuf {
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

fn instance_row(instances: &Instances, instance: &Instance) -> LibraryRow {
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
    let account = match (&config.username, config.profile.unwrap_or(false)) {
        (Some(name), true) => format!("saved account {name}"),
        (Some(name), false) => format!("offline, {name}"),
        (None, _) => "offline".into(),
    };
    details.push(("Account", account));
    let java = config.java.as_ref().map(|j| j.display().to_string());
    for (label, value) in [
        ("Memory", config.ram.clone()),
        ("Java", java),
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
    let mut played = String::new();
    match instances.playtime(&instance.name) {
        Ok(time) if time.launches > 0 => {
            played = duration(time.total_seconds);
            details.push(("Playtime", format!("{played} ({} launches)", time.launches)));
            details.push(("Last", duration(time.last_session_seconds)));
            if let Some(at) = time.last_played {
                details.push(("Played", format!("{} UTC", date(at))));
            }
        }
        Ok(_) => details.push(("Playtime", "never played".into())),
        Err(e) => details.push(("Playtime", e.to_string())),
    }
    details.push(("Folder", short(&instance.dir)));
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
        broken: false,
        played,
        details: cleaned(details),
        icon: icon(&instance.dir),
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
            target.loader = match (&config.fabric, &config.neoforge) {
                (Some(_), _) => Some("fabric"),
                (_, Some(_)) => Some("neoforge"),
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
    if !dir.is_dir() {
        details.push(("Problem", "the directory is not there".into()));
    }
    LibraryRow {
        broken: !dir.is_dir(),
        icon: icon(&dir),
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
            Ok(instance) => instance_row(instances, &instance),
            // Listed all the same, so it can be seen and deleted
            Err(e) => LibraryRow {
                broken: true,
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
