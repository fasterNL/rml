//! Reads what can be suggested for a field of a form.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::time::Duration;

use super::suggest::{Ask, Candidate};
use super::text::{clean, sanitize};
use super::versions;

/// More are of no use in a list.
const MOST: usize = 2000;

/// Commands that also take a version which is not installed.
fn takes_any_version(command: &str) -> bool {
    matches!(
        command,
        "instance create" | "instance edit" | "server builds" | "versions install"
    ) || command.starts_with("modrinth")
        || command.starts_with("curseforge")
}

pub async fn find(ask: Ask) -> Vec<Candidate> {
    let mut found = match ask.id.as_str() {
        "version_id" | "version" | "game_version" | "id" if takes_any_version(&ask.command) => {
            game_versions(ask.offline).await
        }
        loader @ ("fabric" | "quilt" | "neoforge" | "forge") if !ask.about.is_empty() => {
            loaders(loader, &ask.about, ask.offline).await
        }
        #[cfg(feature = "server")]
        "core_version" if ask.command.starts_with("server") && !ask.offline => {
            core_builds(&ask.about).await
        }
        #[cfg(feature = "modrinth")]
        "take" | "files" if matches!(&*ask.command, "instance upgrade" | "instance repair") => {
            // Finding them can ask Modrinth about mods the pack does not have
            if ask.offline {
                Vec::new()
            } else {
                tokio::time::sleep(Duration::from_millis(250)).await;
                pack_paths(&ask).await
            }
        }
        #[cfg(feature = "ely")]
        "tag" | "uploader" | "term" if ask.command.starts_with("ely") => {
            if ask.offline || ask.about.is_empty() {
                Vec::new()
            } else {
                // Typing goes on, and then this one is given up
                tokio::time::sleep(Duration::from_millis(250)).await;
                skin_words(&ask).await
            }
        }
        _ => {
            let work = tokio::task::spawn_blocking(move || local(&ask));
            work.await.unwrap_or_default()
        }
    };
    found.truncate(MOST);
    // It is typed as it is, so one that cannot be shown is not offered
    found.retain(|c| !c.value.is_empty() && sanitize(&c.value) == c.value);
    for candidate in &mut found {
        candidate.help = clean(&candidate.help);
    }
    found
}

/// The installed ones first, then releases, then the rest.
async fn game_versions(offline: bool) -> Vec<Candidate> {
    let wait = Duration::from_secs(10);
    let rows = match tokio::time::timeout(wait, versions::game_versions(offline)).await {
        Ok(rows) => rows,
        Err(_) => versions::game_versions(true).await,
    };
    let (mut rows, _) = rows.unwrap_or_default();
    rows.sort_by_key(|row| (!row.installed, row.kind != "release"));
    rows.into_iter()
        .map(|row| {
            let help = if row.installed {
                "installed".to_string()
            } else {
                format!("{} {}", row.kind, row.date)
            };
            Candidate::new(row.id, help)
        })
        .collect()
}

async fn loaders(loader: &str, version: &str, offline: bool) -> Vec<Candidate> {
    let rows = match versions::loader_versions(loader, version, offline).await {
        Ok(rows) => rows,
        Err(_) => versions::loader_versions(loader, version, true)
            .await
            .unwrap_or_default(),
    };
    let mut rows: Vec<Candidate> = rows
        .into_iter()
        .map(|row| Candidate::new(row.version, if row.installed { "installed" } else { "" }))
        .collect();
    rows.sort_by_key(|row| row.help.is_empty());
    rows.insert(
        0,
        Candidate::new("latest", "the newest at the first launch"),
    );
    rows
}

/// The builds for `core version`, newest first.
#[cfg(feature = "server")]
async fn core_builds(about: &str) -> Vec<Candidate> {
    use rmlib::extra::server::{ServerCore, core_builds};
    let found = about.split_once(' ').and_then(|(core, version)| {
        let core = ServerCore::parse(core)?;
        (!version.is_empty()).then_some((core, version))
    });
    let Some((core, version)) = found else {
        return Vec::new();
    };
    let wait = Duration::from_secs(10);
    let builds = tokio::time::timeout(wait, core_builds(core, version)).await;
    let builds = builds.ok().and_then(Result::ok).unwrap_or_default();
    builds
        .into_iter()
        .map(|b| Candidate::new(b.id, if b.stable { "stable" } else { "not stable" }))
        .collect()
}

#[cfg(feature = "curseforge")]
fn curseforge() -> Option<rmlib::extra::curseforge::CurseForge> {
    crate::cli::commands::curseforge::key::find().ok().flatten()
}

/// What `--take` of `instance upgrade` and the files of `instance repair` can be: the
/// paths that their plan would leave as they are, and the missing ones.
#[cfg(feature = "modrinth")]
async fn pack_paths(ask: &Ask) -> Vec<Candidate> {
    use rmlib::extra::instances::{Instances, KeptReason, PackRepairOptions, PackUpdateOptions};
    let Some((name, archive)) = ask.about.split_once('\n') else {
        return Vec::new();
    };
    let Ok(instances) = Instances::load() else {
        return Vec::new();
    };
    let archive = (!archive.is_empty()).then(|| musutils::fs::expand(archive));
    let plan = async {
        if ask.command == "instance repair" {
            let mut options = PackRepairOptions::default();
            options.archive = archive;
            #[cfg(feature = "curseforge")]
            {
                options.curseforge = curseforge();
            }
            instances.plan_pack_repair(name, &options).await.ok()
        } else {
            #[cfg_attr(not(feature = "curseforge"), allow(unused_mut))]
            let mut options = PackUpdateOptions::default();
            #[cfg(feature = "curseforge")]
            {
                options.curseforge = curseforge();
            }
            let archive = archive?;
            instances
                .plan_pack_update(name, &archive, &options)
                .await
                .ok()
        }
    };
    let wait = Duration::from_secs(10);
    let Ok(Some(plan)) = tokio::time::timeout(wait, plan).await else {
        return Vec::new();
    };
    let missing = (ask.command == "instance repair").then_some(plan.added);
    plan.kept
        .into_iter()
        // Not in the other version: there is nothing to take
        .filter(|kept| kept.reason != KeptReason::Dropped)
        .map(|kept| Candidate::new(kept.path, kept.reason.as_str()))
        .chain(
            missing
                .into_iter()
                .flatten()
                .map(|path| Candidate::new(path, "missing")),
        )
        .collect()
}

#[cfg(feature = "ely")]
async fn skin_words(ask: &Ask) -> Vec<Candidate> {
    let site = rmlib::extra::ely::skins::ElySkins::anonymous();
    if ask.id == "tag" || ask.command.ends_with("tags") {
        let tags = site.tags(&ask.about).await.unwrap_or_default();
        return tags.into_iter().map(|t| Candidate::new(t, "")).collect();
    }
    let users = site.users(&ask.about).await.unwrap_or_default();
    users
        .into_iter()
        .map(|user| Candidate::new(user.nickname, ""))
        .collect()
}

/// The server list of the form's game directory, not of the default one.
#[cfg(feature = "resman-servers")]
fn servers(dir: &std::path::Path, ask: &Ask) -> Vec<Candidate> {
    use crate::cli::completion::{server_addresses_in, server_selectors_in};
    let servers = rmlib::extra::resman::servers::Servers::at(dir);
    let found = if ask.command == "run" {
        server_addresses_in(&servers, OsStr::new(""))
    } else {
        server_selectors_in(&servers, OsStr::new(""))
    };
    found
        .into_iter()
        .map(|candidate| {
            let help = candidate.get_help().map(|h| h.to_string());
            let value = candidate.get_value().to_string_lossy();
            Candidate::new(value, help.unwrap_or_default())
        })
        .collect()
}

fn local(ask: &Ask) -> Vec<Candidate> {
    // Of the instance in the form, not of the directory of the interface
    #[cfg(feature = "server")]
    if ask.command == "server create" && ask.id == "world" {
        let found = rmlib::extra::instances::Instances::load()
            .and_then(|instances| instances.get(&ask.about));
        let names = found.ok().and_then(|instance| {
            let worlds = rmlib::extra::resman::worlds::Worlds::of(&instance);
            worlds.names().ok()
        });
        let names = names.unwrap_or_default().into_iter();
        return names.map(|name| Candidate::new(name, "")).collect();
    }
    #[cfg(feature = "resman-worlds")]
    if let Some(dir) = &ask.game_dir
        && matches!(ask.id.as_str(), "world" | "backup")
    {
        return worlds(dir, ask);
    }
    #[cfg(feature = "resman-screenshots")]
    if let Some(dir) = &ask.game_dir
        && ask.command.starts_with("resman screenshots")
        && matches!(ask.id.as_str(), "name" | "names")
    {
        use rmlib::extra::resman::screenshots::Screenshots;
        let shots = Screenshots::at(dir.clone()).list().unwrap_or_default();
        return shots
            .into_iter()
            .map(|shot| Candidate::new(shot.name, ""))
            .collect();
    }
    #[cfg(feature = "resman-servers")]
    if let Some(dir) = &ask.game_dir
        && ask.id == "server"
    {
        return servers(dir, ask);
    }
    let mut found: Vec<Candidate> = Vec::new();
    // These take a file of one kind: the completer would list only the directory
    // of the interface
    let only = match ask.id.as_str() {
        "jar" if ask.command == "run" => Some("jar"),
        "version_json" if ask.command == "run" => Some("json"),
        _ => None,
    };
    if let Some(completer) = &ask.completer
        && only.is_none()
        && ask.about.is_empty()
    {
        for candidate in completer.0.complete(OsStr::new("")) {
            let help = candidate.get_help().map(|h| h.to_string());
            let value = candidate.get_value().to_string_lossy();
            found.push(Candidate::new(value, help.unwrap_or_default()));
        }
    }
    // A runtime has a name; files are for those who start to write a path
    if ask.path && (found.is_empty() || !ask.about.is_empty()) {
        found.extend(files(ask, only));
    }
    found
}

#[cfg(feature = "resman-worlds")]
fn worlds(dir: &std::path::Path, ask: &Ask) -> Vec<Candidate> {
    use rmlib::extra::resman::worlds::Worlds;
    let worlds = Worlds::at(dir.to_path_buf());
    if ask.id == "backup" {
        let backups = worlds.backups(&ask.about).unwrap_or_default();
        return backups
            .into_iter()
            .map(|backup| Candidate::new(backup.id, ""))
            .collect();
    }
    let here = worlds.names().unwrap_or_default();
    let mut found: Vec<Candidate> = here.iter().map(|w| Candidate::new(w, "")).collect();
    if ask.command.starts_with("resman") {
        let gone = worlds.backed_up_names().unwrap_or_default();
        let gone = gone.into_iter().filter(|w| !here.contains(w));
        found.extend(gone.map(|w| Candidate::new(w, "only backups")));
    }
    found
}

/// The entries of the typed directory, directories first; of the files, only
/// those with the extension `only`.
fn files(ask: &Ask, only: Option<&str>) -> Vec<Candidate> {
    let mut typed = ask.about.clone();
    let game = ask.game_dir.as_deref();
    // Where the files of these commands are
    let group = match ask.command.split(' ').nth(1) {
        Some("mods") => Some("mods"),
        Some("resourcepacks") => Some("resourcepacks"),
        Some("shaders") => Some("shaderpacks"),
        _ => None,
    };
    if typed.is_empty()
        && ask.command.starts_with("resman")
        && !ask.directory
        && let (Some(game), Some(group)) = (game, group)
    {
        typed = format!("{}/", game.join(group).display());
    }
    // Settings of an instance are relative to it
    let base = game.filter(|_| ask.command == "instance edit" && ask.id != "java");
    let dir = musutils::fs::expand(&typed);
    let dir = match base {
        Some(base) if !dir.is_absolute() || typed.is_empty() => base.join(&typed),
        _ if typed.is_empty() => PathBuf::from("."),
        _ => dir,
    };
    let mut found: Vec<(bool, String)> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .take(MOST)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let is_dir = entry.path().is_dir();
            let wanted = only.is_none_or(|only| {
                std::path::Path::new(&name)
                    .extension()
                    .is_some_and(|e| e == only)
            });
            let shown = is_dir || (!ask.directory && wanted);
            (!name.starts_with('.') && shown).then_some((is_dir, name))
        })
        .collect();
    found.sort_by(|a, b| (!a.0, &a.1).cmp(&(!b.0, &b.1)));
    found
        .into_iter()
        .map(|(is_dir, name)| {
            let end = if is_dir { "/" } else { "" };
            Candidate::new(format!("{typed}{name}{end}"), "")
        })
        .collect()
}
