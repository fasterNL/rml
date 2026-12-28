use clap_complete::engine::{CompletionCandidate, PathCompleter, ValueCompleter};
use std::ffi::OsStr;
use std::path::Path;

/// Return installed Minecraft version IDs matching the current shell word.
/// Files with this extension, and the directories on the way to them.
fn files_of(extension: &'static str, current: &OsStr) -> Vec<CompletionCandidate> {
    PathCompleter::any()
        .filter(move |path| path.is_file() && path.extension().is_some_and(|e| e == extension))
        .complete(current)
}

pub fn jar_files(current: &OsStr) -> Vec<CompletionCandidate> {
    files_of("jar", current)
}

#[cfg(all(feature = "modrinth", feature = "server"))]
pub fn mrpack_files(current: &OsStr) -> Vec<CompletionCandidate> {
    files_of("mrpack", current)
}

#[cfg(all(feature = "modrinth", feature = "instances"))]
pub fn pack_files(current: &OsStr) -> Vec<CompletionCandidate> {
    PathCompleter::any()
        .filter(|path| {
            let known = |e: &OsStr| e == "mrpack" || (cfg!(feature = "curseforge") && e == "zip");
            path.is_file() && path.extension().is_some_and(known)
        })
        .complete(current)
}

#[cfg(feature = "curseforge")]
pub fn curseforge_loaders(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let names = rmlib::extra::curseforge::LOADERS
        .iter()
        .map(|(name, _)| *name);
    let mut names: Vec<&str> = names.filter(|name| name.starts_with(&*prefix)).collect();
    names.sort();
    names.into_iter().map(CompletionCandidate::new).collect()
}

pub fn json_files(current: &OsStr) -> Vec<CompletionCandidate> {
    files_of("json", current)
}

pub fn installed_versions_in(versions_dir: &Path, current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let Ok(entries) = std::fs::read_dir(versions_dir) else {
        return Vec::new();
    };

    let mut versions = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let id = entry.file_name();
            let id_str = id.to_str()?;
            (id_str.starts_with(prefix.as_ref())
                && entry.path().join(format!("{id_str}.json")).is_file())
            .then(|| id_str.to_owned())
        })
        .collect::<Vec<_>>();
    versions.sort();
    versions.dedup();
    versions.into_iter().map(CompletionCandidate::new).collect()
}

pub fn installed_versions(current: &OsStr) -> Vec<CompletionCandidate> {
    let Ok(paths) = rmlib::core::config::Paths::load() else {
        return Vec::new();
    };
    installed_versions_in(&paths.versions_pathbuf(), current)
}

#[cfg(feature = "modrinth")]
/// Return the supported Modrinth loader tags matching the current shell word.
pub fn modrinth_loaders(current: &OsStr) -> Vec<CompletionCandidate> {
    const LOADERS: &[&str] = &[
        "bukkit",
        "bungeecord",
        "canvas",
        "fabric",
        "folia",
        "forge",
        "iris",
        "liteloader",
        "minecraft",
        "modloader",
        "modloaderlegacy",
        "neoforge",
        "paper",
        "purpur",
        "quilt",
        "rift",
        "spigot",
        "sponge",
        "velocity",
        "waterfall",
    ];
    let prefix = current.to_string_lossy();
    LOADERS
        .iter()
        .copied()
        .filter(|loader| loader.starts_with(prefix.as_ref()))
        .map(CompletionCandidate::new)
        .collect()
}

#[cfg(feature = "resman-shaders")]
pub fn installed_shaders(current: &OsStr) -> Vec<CompletionCandidate> {
    let Ok(game_path) = super::commands::resman::game_directory(None) else {
        return Vec::new();
    };
    installed_shaders_in(
        &rmlib::extra::resman::shaders::shaders_dir(&game_path),
        current,
    )
}

#[cfg(feature = "resman-shaders")]
pub fn installed_shaders_in(dir: &Path, current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    rmlib::extra::resman::shaders::scan_dir(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|shader| shader.filename.starts_with(prefix.as_ref()))
        .map(|shader| CompletionCandidate::new(shader.filename))
        .collect()
}

#[cfg(any(
    feature = "fabric",
    feature = "quilt",
    feature = "neoforge",
    feature = "forge"
))]
/// Return installed versions of a modloader matching the current shell word.
pub fn installed_modloader_versions_in(
    versions_dir: &Path,
    modloader: &str,
    current: &OsStr,
) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let loader_dir = versions_dir.join("modloaders").join(modloader);
    let Ok(game_versions) = std::fs::read_dir(loader_dir) else {
        return Vec::new();
    };

    let mut versions = Vec::new();
    for game_version in game_versions.filter_map(Result::ok) {
        if !game_version.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(game_version.path()) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let id = entry.file_name();
            let Some(id) = id.to_str() else {
                continue;
            };
            if !id.starts_with(prefix.as_ref()) {
                continue;
            }
            // Fabric, Quilt and Forge store <loader-version>.json directly under the Minecraft
            // version directory; NeoForge stores it one directory deeper.
            let direct_json = entry.path().is_file() && id.ends_with(".json");
            let nested_json = entry.file_type().is_ok_and(|kind| kind.is_dir())
                && entry.path().join(format!("{id}.json")).is_file();
            if direct_json {
                versions.push(id.trim_end_matches(".json").to_owned());
            } else if nested_json {
                versions.push(id.to_owned());
            }
        }
    }
    if "latest".starts_with(prefix.as_ref()) {
        versions.push("latest".to_owned());
    }
    versions.sort();
    versions.dedup();
    versions.into_iter().map(CompletionCandidate::new).collect()
}

#[cfg(feature = "fabric")]
pub fn installed_fabric_versions(current: &OsStr) -> Vec<CompletionCandidate> {
    let Ok(paths) = rmlib::core::config::Paths::load() else {
        return Vec::new();
    };
    installed_modloader_versions_in(&paths.versions_pathbuf(), "fabric", current)
}

#[cfg(feature = "quilt")]
pub fn installed_quilt_versions(current: &OsStr) -> Vec<CompletionCandidate> {
    let Ok(paths) = rmlib::core::config::Paths::load() else {
        return Vec::new();
    };
    installed_modloader_versions_in(&paths.versions_pathbuf(), "quilt", current)
}

#[cfg(feature = "neoforge")]
pub fn installed_neoforge_versions(current: &OsStr) -> Vec<CompletionCandidate> {
    let Ok(paths) = rmlib::core::config::Paths::load() else {
        return Vec::new();
    };
    installed_modloader_versions_in(&paths.versions_pathbuf(), "neoforge", current)
}

#[cfg(feature = "forge")]
pub fn installed_forge_versions(current: &OsStr) -> Vec<CompletionCandidate> {
    let Ok(paths) = rmlib::core::config::Paths::load() else {
        return Vec::new();
    };
    installed_modloader_versions_in(&paths.versions_pathbuf(), "forge", current)
}

/// The value of `flag` in the command line being completed.
#[cfg(any(
    feature = "instances",
    feature = "resman-worlds",
    feature = "resman-screenshots",
    feature = "resman-servers"
))]
fn typed_value(words: &[String], flag: &str) -> Option<String> {
    words.iter().enumerate().find_map(|(at, word)| {
        if word == flag {
            words.get(at + 1).cloned()
        } else {
            word.strip_prefix(flag)?
                .strip_prefix('=')
                .map(str::to_string)
        }
    })
}

#[cfg(any(
    feature = "instances",
    feature = "resman-worlds",
    feature = "resman-screenshots",
    feature = "resman-servers"
))]
fn typed_words() -> Vec<String> {
    std::env::args_os()
        .filter_map(|w| w.into_string().ok())
        .collect()
}

/// The instances, in the directory of a typed `--instances` if there is one.
#[cfg(feature = "instances")]
fn typed_instances() -> Option<rmlib::extra::instances::Instances> {
    use rmlib::extra::instances::Instances;
    match typed_value(&typed_words(), "--instances") {
        Some(dir) => Some(Instances::at(dir)),
        None => Instances::load().ok(),
    }
}

#[cfg(feature = "instances")]
pub fn instance_names(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    typed_instances()
        .and_then(|instances| instances.names().ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|name| name.starts_with(prefix.as_ref()))
        .map(CompletionCandidate::new)
        .collect()
}

/// What `rml run` takes: installed versions and instances.
#[cfg(feature = "instances")]
pub fn run_targets(current: &OsStr) -> Vec<CompletionCandidate> {
    let mut targets = match typed_value(&typed_words(), "--versions") {
        Some(dir) => installed_versions_in(&musutils::fs::expand(dir), current),
        None => installed_versions(current),
    };
    for instance in instance_names(current) {
        if !targets
            .iter()
            .any(|t| t.get_value() == instance.get_value())
        {
            targets.push(instance);
        }
    }
    targets
}

/// The positional words typed after `rml resman worlds <command>`.
#[cfg(feature = "resman-worlds")]
fn world_words(words: &[String]) -> Vec<&str> {
    let Some(at) = words.iter().position(|w| w == "worlds") else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut rest = words.iter().skip(at + 2);
    while let Some(word) = rest.next() {
        match word.as_str() {
            "--as" | "--keep" | "--instance-name" | "--game-path" => {
                rest.next();
            }
            _ if word.starts_with('-') => {}
            _ => found.push(word.as_str()),
        }
    }
    found
}

/// The worlds the typed `--instance-name` or `--game-path` names, else the default.
#[cfg(feature = "resman-worlds")]
fn typed_worlds(words: &[String]) -> Option<rmlib::extra::resman::worlds::Worlds> {
    use rmlib::extra::resman::worlds::Worlds;
    #[cfg(feature = "instances")]
    if let Some(name) = typed_value(words, "--instance-name") {
        return Some(Worlds::of(&typed_instances()?.get(&name).ok()?));
    }
    let game_path = typed_value(words, "--game-path").map(std::path::PathBuf::from);
    super::commands::resman::game_directory(game_path.as_deref())
        .ok()
        .map(Worlds::at)
}

/// Worlds in `saves` and worlds that only have backups.
#[cfg(feature = "resman-worlds")]
pub fn world_names_in(
    worlds: &rmlib::extra::resman::worlds::Worlds,
    current: &OsStr,
) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let mut names = worlds.names().unwrap_or_default();
    names.extend(worlds.backed_up_names().unwrap_or_default());
    names.sort();
    names.dedup();
    names
        .into_iter()
        .filter(|name| name.starts_with(prefix.as_ref()))
        .map(CompletionCandidate::new)
        .collect()
}

#[cfg(feature = "resman-worlds")]
pub fn world_names(current: &OsStr) -> Vec<CompletionCandidate> {
    typed_worlds(&typed_words())
        .map(|worlds| world_names_in(&worlds, current))
        .unwrap_or_default()
}

/// The worlds of the instance of a typed `--from-instance`.
#[cfg(feature = "server")]
pub fn from_instance_worlds(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    typed_value(&typed_words(), "--from-instance")
        .and_then(|name| typed_instances()?.get(&name).ok())
        .and_then(|instance| {
            rmlib::extra::resman::worlds::Worlds::of(&instance)
                .names()
                .ok()
        })
        .unwrap_or_default()
        .into_iter()
        .filter(|name| name.starts_with(prefix.as_ref()))
        .map(CompletionCandidate::new)
        .collect()
}

#[cfg(feature = "resman-worlds")]
pub fn backup_ids(current: &OsStr) -> Vec<CompletionCandidate> {
    let words = typed_words();
    // The world, then the id being typed; PowerShell leaves out an empty one
    let [world, ..] = world_words(&words)[..] else {
        return Vec::new();
    };
    let prefix = current.to_string_lossy();
    typed_worlds(&words)
        .and_then(|worlds| worlds.backups(world).ok())
        .unwrap_or_default()
        .into_iter()
        .filter(|backup| backup.id.starts_with(prefix.as_ref()))
        .map(|backup| CompletionCandidate::new(backup.id))
        .collect()
}

/// The screenshots of the typed `--instance-name` or `--game-path`, else of the default.
#[cfg(feature = "resman-screenshots")]
fn typed_screenshots(words: &[String]) -> Option<rmlib::extra::resman::screenshots::Screenshots> {
    use rmlib::extra::resman::screenshots::Screenshots;
    #[cfg(feature = "instances")]
    if let Some(name) = typed_value(words, "--instance-name") {
        return Some(Screenshots::of(&typed_instances()?.get(&name).ok()?));
    }
    let game_path = typed_value(words, "--game-path").map(std::path::PathBuf::from);
    super::commands::resman::game_directory(game_path.as_deref())
        .ok()
        .map(Screenshots::at)
}

/// The screenshots of the typed target, newest first.
#[cfg(feature = "resman-screenshots")]
pub fn screenshot_names(current: &OsStr) -> Vec<CompletionCandidate> {
    typed_screenshots(&typed_words())
        .map(|screenshots| screenshot_names_in(&screenshots, current))
        .unwrap_or_default()
}

#[cfg(feature = "resman-screenshots")]
pub fn screenshot_names_in(
    screenshots: &rmlib::extra::resman::screenshots::Screenshots,
    current: &OsStr,
) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    screenshots
        .list()
        .unwrap_or_default()
        .into_iter()
        .filter(|shot| shot.name.starts_with(prefix.as_ref()))
        .map(|shot| CompletionCandidate::new(shot.name))
        .collect()
}

/// The server list `rml run` or `rml resman servers` is about, going by the typed words.
#[cfg(feature = "resman-servers")]
fn typed_servers(words: &[String]) -> Option<rmlib::extra::resman::servers::Servers> {
    use rmlib::extra::resman::servers::Servers;
    #[cfg(feature = "instances")]
    if let Some(name) = typed_value(words, "--instance-name") {
        return Some(Servers::of(&typed_instances()?.get(&name).ok()?));
    }
    if let Some(dir) =
        typed_value(words, "--game-path").or_else(|| typed_value(words, "--instance"))
    {
        return Some(Servers::at(musutils::fs::expand(dir)));
    }
    // The instance given to `rml run` as its target
    #[cfg(feature = "instances")]
    if let Some(at) = words.iter().position(|w| w == "run")
        && let Some(instances) = typed_instances()
        && let Some(instance) = words[at + 1..]
            .iter()
            .filter(|w| !w.starts_with('-'))
            .find_map(|w| instances.get(w).ok())
    {
        return Some(Servers::of(&instance));
    }
    super::commands::resman::game_directory(None)
        .ok()
        .map(Servers::at)
}

#[cfg(feature = "resman-servers")]
fn server_candidate(value: &str, help: &str) -> CompletionCandidate {
    let help = help.replace(char::is_control, " ");
    CompletionCandidate::new(value).help(Some(help.into()))
}

/// What `--server` can take from a list, each address once.
#[cfg(feature = "resman-servers")]
pub fn server_addresses_in(
    servers: &rmlib::extra::resman::servers::Servers,
    current: &OsStr,
) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let mut seen = std::collections::HashSet::new();
    servers
        .list()
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.address.parse::<rmlib::core::run::ServerAddress>().is_ok())
        .filter(|s| s.address.starts_with(prefix.as_ref()) && seen.insert(s.address.clone()))
        .map(|s| server_candidate(&s.address, &s.name))
        .collect()
}

#[cfg(feature = "resman-servers")]
pub fn server_addresses(current: &OsStr) -> Vec<CompletionCandidate> {
    typed_servers(&typed_words())
        .map(|servers| server_addresses_in(&servers, current))
        .unwrap_or_default()
}

/// For each server the first of its name, address and number that means only it.
#[cfg(feature = "resman-servers")]
pub fn server_selectors_in(
    servers: &rmlib::extra::resman::servers::Servers,
    current: &OsStr,
) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let list = servers.list().unwrap_or_default();
    let only = |value: &str| {
        let number = value.parse::<usize>().ok();
        let fits = list
            .iter()
            .filter(|s| s.name == value || s.address == value || Some(s.index) == number);
        !value.is_empty() && !value.contains(char::is_control) && fits.count() == 1
    };
    list.iter()
        .filter_map(|s| {
            let number = s.index.to_string();
            let value = [&s.name, &s.address, &number]
                .into_iter()
                .find(|v| only(v))?;
            let help = format!("{}: {} {}", s.index, s.name, s.address);
            value
                .starts_with(prefix.as_ref())
                .then(|| server_candidate(value, &help))
        })
        .collect()
}

#[cfg(feature = "resman-servers")]
pub fn server_selectors(current: &OsStr) -> Vec<CompletionCandidate> {
    typed_servers(&typed_words())
        .map(|servers| server_selectors_in(&servers, current))
        .unwrap_or_default()
}

pub fn java_runtimes(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let Ok(paths) = rmlib::core::config::Paths::load() else {
        return Vec::new();
    };
    rmlib::core::java::available_java(&paths.runtime_pathbuf())
        .into_iter()
        .filter(|java| java.name.starts_with(prefix.as_ref()))
        .map(|java| CompletionCandidate::new(java.name))
        .collect()
}

pub fn managed_java_runtimes(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let Ok(paths) = rmlib::core::config::Paths::load() else {
        return Vec::new();
    };
    rmlib::core::java::available_java(&paths.runtime_pathbuf())
        .into_iter()
        .filter(|java| {
            java.kind == rmlib::core::java::JavaKind::Managed
                && java.name.starts_with(prefix.as_ref())
        })
        .map(|java| CompletionCandidate::new(java.name))
        .collect()
}

/// How the profiles of Ely.by are marked.
#[cfg(feature = "profiles")]
pub const ELY: &str = "Ely.by";

#[cfg(feature = "profiles")]
/// The saved accounts, with the service each belongs to.
pub fn profile_names(current: &OsStr) -> Vec<CompletionCandidate> {
    use rmlib::extra::profiles::{ProfileKind, list_profiles};
    let prefix = current.to_string_lossy();
    let mut found = Vec::new();
    for (kind, service) in [(ProfileKind::Ms, "Microsoft"), (ProfileKind::Ely, ELY)] {
        for name in list_profiles(kind).unwrap_or_default() {
            if name.starts_with(prefix.as_ref()) {
                found.push(CompletionCandidate::new(name).help(Some(service.into())));
            }
        }
    }
    found
}

#[cfg(feature = "instances")]
/// Nicknames that instances play with.
pub fn nicknames(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    let Some(instances) = typed_instances() else {
        return Vec::new();
    };
    let mut names: Vec<String> = instances
        .names()
        .unwrap_or_default()
        .iter()
        .filter_map(|name| instances.get(name).ok())
        .filter(|instance| !instance.config.profile.unwrap_or(false))
        .filter_map(|instance| instance.config.username)
        .filter(|name| name.starts_with(prefix.as_ref()))
        .collect();
    names.sort();
    names.dedup();
    names.into_iter().map(CompletionCandidate::new).collect()
}

fn known(all: &[(&str, &'static str)], current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    all.iter()
        .filter(|(value, _)| value.starts_with(prefix.as_ref()))
        .map(|(value, help)| CompletionCandidate::new(*value).help(Some((*help).into())))
        .collect()
}

#[cfg(feature = "instances")]
/// Icons of instances and servers.
pub fn icons(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    rmlib::core::icons::names()
        .into_iter()
        .filter(|name| name.starts_with(prefix.as_ref()))
        .map(CompletionCandidate::new)
        .collect()
}

/// The servers of `rml server`, not those of the multiplayer list.
#[cfg(feature = "server")]
pub fn own_servers(current: &OsStr) -> Vec<CompletionCandidate> {
    use rmlib::extra::server::Servers;
    let prefix = current.to_string_lossy();
    let Ok(servers) = Servers::load() else {
        return Vec::new();
    };
    let names = servers.names().unwrap_or_default().into_iter();
    names
        .filter(|name| name.starts_with(prefix.as_ref()))
        .map(|name| {
            let version = servers.get(&name).map(|server| server.config.version_id);
            CompletionCandidate::new(name).help(version.ok().map(Into::into))
        })
        .collect()
}

/// Directories that `server adopt` takes.
#[cfg(feature = "server")]
pub fn found_servers(current: &OsStr) -> Vec<CompletionCandidate> {
    use rmlib::extra::server::Servers;
    let prefix = current.to_string_lossy();
    let found = Servers::load().and_then(|servers| servers.found());
    let found = found.unwrap_or_default().into_iter();
    found
        .filter(|dir| dir.name.starts_with(prefix.as_ref()))
        .map(|dir| CompletionCandidate::new(dir.name).help(dir.version.map(Into::into)))
        .collect()
}

/// The server named in the typed words of `rml server ...`.
#[cfg(feature = "server")]
fn typed_own_server() -> Option<rmlib::extra::server::Server> {
    let words = typed_words();
    let at = words.iter().position(|w| w == "server")?;
    // After the command, or the group and its command
    let skip = if words.get(at + 1)? == "datapack" {
        3
    } else {
        2
    };
    let name = words.get(at + skip..)?;
    let name = name.iter().find(|w| !w.starts_with('-'))?;
    rmlib::extra::server::Servers::load().ok()?.get(name).ok()
}

#[cfg(feature = "server")]
fn values(
    all: impl IntoIterator<Item = (String, String)>,
    current: &OsStr,
) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    all.into_iter()
        .filter(|(value, _)| value.starts_with(prefix.as_ref()))
        .map(|(value, help)| CompletionCandidate::new(value).help(Some(help.into())))
        .collect()
}

#[cfg(feature = "server")]
pub fn server_backups(current: &OsStr) -> Vec<CompletionCandidate> {
    let backups = typed_own_server().and_then(|server| {
        let world = server.world_name().ok()?;
        server.worlds().backups(&world).ok()
    });
    let backups = backups.unwrap_or_default().into_iter();
    values(
        backups.map(|b| (b.id, b.reason.as_str().to_string())),
        current,
    )
}

/// Those on a list of the server, and who is online.
#[cfg(feature = "server")]
pub fn server_players(current: &OsStr) -> Vec<CompletionCandidate> {
    use rmlib::extra::server::{PlayerList, Servers};
    let Some(server) = typed_own_server() else {
        return Vec::new();
    };
    let online = Servers::load().and_then(|servers| servers.status(&server.name));
    let online = online.map(|status| status.players).unwrap_or_default();
    let mut found: Vec<(String, String)> = online
        .into_iter()
        .map(|name| (name, "online".to_string()))
        .collect();
    for list in PlayerList::ALL {
        for entry in server.players(list).unwrap_or_default() {
            if found.iter().all(|(name, _)| *name != entry.name) {
                found.push((entry.name, list.as_str().to_string()));
            }
        }
    }
    found.retain(|(name, _)| !name.chars().any(char::is_control));
    values(found, current)
}

#[cfg(feature = "server")]
pub fn server_datapacks(current: &OsStr) -> Vec<CompletionCandidate> {
    let packs = typed_own_server().and_then(|server| server.datapacks().ok());
    let packs = packs.unwrap_or_default().into_iter();
    let packs = packs.filter(|p| !p.name.chars().any(char::is_control));
    values(
        packs.map(|p| {
            let state = if p.enabled { "enabled" } else { "disabled" };
            (p.name, state.to_string())
        }),
        current,
    )
}

#[cfg(feature = "server")]
pub fn server_listen_addresses(current: &OsStr) -> Vec<CompletionCandidate> {
    const ADDRESSES: &[(&str, &str)] = &[
        ("localhost", "only this computer"),
        ("0.0.0.0", "every network of this computer"),
    ];
    known(ADDRESSES, current)
}

/// Settings of `server.properties` that have no option of their own.
#[cfg(feature = "server")]
const SERVER_PROPERTIES: &[(&str, &str)] = &[
    ("allow-flight", "do not kick players for flying"),
    ("allow-nether", "whether the Nether can be entered"),
    ("enable-command-block", "whether command blocks work"),
    ("enforce-whitelist", "kick who is taken off the whitelist"),
    ("force-gamemode", "always join in the default game mode"),
    ("generate-structures", "villages and other structures"),
    ("hardcore", "one life"),
    ("level-name", "directory of the world"),
    ("level-seed", "seed of a new world"),
    ("level-type", "kind of a new world"),
    ("op-permission-level", "what operators may do, 1 to 4"),
    (
        "player-idle-timeout",
        "minutes until an idle player is kicked",
    ),
    ("pvp", "whether players can hurt each other"),
    ("resource-pack", "URL of a resource pack"),
    ("simulation-distance", "chunks around a player that live"),
    ("spawn-animals", ""),
    ("spawn-monsters", ""),
    ("spawn-npcs", "villagers"),
    (
        "spawn-protection",
        "blocks around the spawn only operators change",
    ),
    ("view-distance", "chunks around a player that are sent"),
];

/// `KEY=` for `--set`.
#[cfg(feature = "server")]
pub fn server_property_values(current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy();
    SERVER_PROPERTIES
        .iter()
        .filter(|(key, _)| key.starts_with(prefix.as_ref()))
        .map(|(key, help)| CompletionCandidate::new(format!("{key}=")).help(Some((*help).into())))
        .collect()
}

/// `KEY` for `--unset`.
#[cfg(feature = "server")]
pub fn server_property_names(current: &OsStr) -> Vec<CompletionCandidate> {
    const OWN: &[(&str, &str)] = &[
        ("ram", "memory: 4G"),
        ("icon", "none chosen"),
        ("java", "the Java the version needs"),
        ("jvm-args", "none"),
        ("auto-restart", "off"),
        ("server-ip", "every network of this computer"),
        ("server-port", "25565"),
        ("online-mode", "on"),
        ("white-list", "off"),
        ("max-players", "20"),
        ("gamemode", "survival"),
        ("difficulty", "easy"),
        ("motd", "A Minecraft Server"),
    ];
    let mut found = known(OWN, current);
    found.extend(known(SERVER_PROPERTIES, current));
    found
}

pub fn memory_sizes(current: &OsStr) -> Vec<CompletionCandidate> {
    const SIZES: &[(&str, &str)] = &[
        ("2G", "old versions"),
        ("3G", ""),
        ("4G", "the default"),
        ("6G", "mods"),
        ("8G", "large modpacks"),
        ("10G", ""),
        ("12G", ""),
        ("16G", ""),
        ("24G", ""),
        ("32G", ""),
    ];
    known(SIZES, current)
}

#[cfg(feature = "instances")]
pub fn window_sizes(current: &OsStr) -> Vec<CompletionCandidate> {
    const SIZES: &[(&str, &str)] = &[
        ("854x480", "the default of Minecraft"),
        ("1280x720", "HD"),
        ("1600x900", ""),
        ("1920x1080", "Full HD"),
        ("2560x1440", "QHD"),
        ("3840x2160", "4K"),
    ];
    known(SIZES, current)
}

pub fn jvm_args(current: &OsStr) -> Vec<CompletionCandidate> {
    const ARGS: &[(&str, &str)] = &[
        (
            "-XX:+UseZGC",
            "short pauses, more memory; Java 17 and newer",
        ),
        ("-XX:+UseG1GC", "the usual garbage collector"),
        ("-XX:+UseShenandoahGC", "short pauses; not in every Java"),
        ("-XX:+AlwaysPreTouch", "takes all memory at the start"),
        ("-Xss4M", "larger stacks, for some large modpacks"),
    ];
    known(ARGS, current)
}

pub fn game_args(current: &OsStr) -> Vec<CompletionCandidate> {
    const ARGS: &[(&str, &str)] = &[
        ("--fullscreen", "starts in full screen"),
        ("--demo", "the demo world"),
    ];
    known(ARGS, current)
}

/// Known tools that are on `PATH`.
pub fn wrappers(current: &OsStr) -> Vec<CompletionCandidate> {
    const TOOLS: &[(&str, &str)] = &[
        ("gamemoderun", "GameMode"),
        ("mangohud", "MangoHud"),
        ("gamemoderun mangohud", "GameMode and MangoHud"),
        ("gamescope --", "gamescope"),
        ("prime-run", "the NVIDIA card of a laptop"),
        ("game-performance", "the performance power profile"),
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs: Vec<_> = std::env::split_paths(&path).collect();
    let here = |tool: &str| dirs.iter().any(|dir| dir.join(tool).is_file());
    let mut found = known(TOOLS, current);
    found.retain(|c| {
        let command = c.get_value().to_string_lossy();
        let mut words = command.split(' ').filter(|w| *w != "--");
        words.all(here)
    });
    found
}

pub fn variables(current: &OsStr) -> Vec<CompletionCandidate> {
    const VARIABLES: &[(&str, &str)] = &[
        ("MANGOHUD=1", "shows MangoHud"),
        ("DRI_PRIME=1", "the second graphics card, with Mesa"),
        ("__NV_PRIME_RENDER_OFFLOAD=1", "the NVIDIA card of a laptop"),
        (
            "__GLX_VENDOR_LIBRARY_NAME=nvidia",
            "goes with the one above",
        ),
        (
            "__GL_THREADED_OPTIMIZATIONS=0",
            "NVIDIA: some crashes at the start",
        ),
        ("vblank_mode=0", "Mesa: no vertical synchronisation"),
    ];
    known(VARIABLES, current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_only_installed_version_directories_matching_prefix() {
        let temp = tempfile::tempdir().unwrap();
        for id in ["1.20.1", "1.20.4", "1.21"] {
            let dir = temp.path().join(id);
            std::fs::create_dir(&dir).unwrap();
            std::fs::write(dir.join(format!("{id}.json")), "{}").unwrap();
        }
        std::fs::create_dir(temp.path().join("1.20.99")).unwrap();

        let actual = installed_versions_in(temp.path(), OsStr::new("1.20"))
            .into_iter()
            .map(|candidate| candidate.get_value().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(actual, ["1.20.1", "1.20.4"]);
    }

    #[cfg(feature = "modrinth")]
    #[test]
    fn suggests_modrinth_loaders_matching_prefix() {
        let values = modrinth_loaders(OsStr::new("fa"))
            .into_iter()
            .map(|candidate| candidate.get_value().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(values, ["fabric"]);
    }

    #[cfg(feature = "quilt")]
    #[test]
    fn suggests_installed_quilt_versions() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("modloaders/quilt/1.21.1");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("0.29.2.json"), "{}").unwrap();
        let values = installed_modloader_versions_in(temp.path(), "quilt", OsStr::new(""))
            .into_iter()
            .map(|candidate| candidate.get_value().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(values, ["0.29.2", "latest"]);
    }

    #[cfg(feature = "forge")]
    #[test]
    fn suggests_installed_forge_versions() {
        let temp = tempfile::tempdir().unwrap();
        for (minecraft, forge) in [("1.20.1", "47.4.32"), ("1.12.2", "14.23.5.2864")] {
            let dir = temp.path().join("modloaders/forge").join(minecraft);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(format!("{forge}.json")), "{}").unwrap();
        }
        // Left by an installation that was stopped
        std::fs::create_dir(temp.path().join("modloaders/forge/.tmpAbc123")).unwrap();
        let suggested = |text: &str| {
            installed_modloader_versions_in(temp.path(), "forge", OsStr::new(text))
                .into_iter()
                .map(|candidate| candidate.get_value().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(suggested(""), ["14.23.5.2864", "47.4.32", "latest"]);
        assert_eq!(suggested("47"), ["47.4.32"]);
    }

    #[cfg(feature = "resman-shaders")]
    #[test]
    fn suggests_installed_shader_names() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("blue.zip"), b"zip").unwrap();
        std::fs::create_dir(temp.path().join("blue-folder")).unwrap();
        std::fs::write(temp.path().join("other.zip"), b"zip").unwrap();
        let values = installed_shaders_in(temp.path(), OsStr::new("blue"))
            .into_iter()
            .map(|candidate| candidate.get_value().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(values, ["blue-folder", "blue.zip"]);
    }
}
