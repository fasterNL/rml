//! Putting a file where it belongs, told by what is in it: a mod, a plugin, a
//! resource or shader pack, a world or a data pack.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use rmlib::extra::resman::worlds::Worlds;
use rmlib::extra::resman::{FileKind, detect, mods, resourcepacks, shaders};
#[cfg(feature = "server")]
use rmlib::extra::server::Servers;

use super::{Outcome, error};

/// Where files are added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// A game directory, such as that of an instance.
    Directory(PathBuf),
    /// A server of one's own, by its name.
    #[cfg(feature = "server")]
    Server(String),
    /// The same among the servers of this directory, as the tests of the window
    /// have them.
    #[cfg(all(feature = "server", feature = "gui"))]
    ServerIn(PathBuf, String),
}

/// The servers of a place that is a server, and its name.
#[cfg(feature = "server")]
fn server_of(place: &Place) -> Option<Outcome<(Servers, &str)>> {
    match place {
        Place::Directory(_) => None,
        Place::Server(name) => Some(Servers::load().map_err(error).map(|s| (s, name.as_str()))),
        #[cfg(feature = "gui")]
        Place::ServerIn(root, name) => Some(Ok((Servers::at(root), name.as_str()))),
    }
}

/// What [`carry_out`] is going to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub source: PathBuf,
    pub place: Place,
    /// Everything the file is; [`Plan::kind`] is what it is added as.
    #[cfg_attr(not(feature = "gui"), allow(dead_code))]
    pub kinds: Vec<FileKind>,
    pub kind: FileKind,
    /// The directory that gets it.
    pub folder: PathBuf,
    /// Its name there; for a world, the one it asks for: a taken one is numbered.
    pub name: String,
    /// Whether a file of this name is there, enabled or disabled.
    pub replaces: bool,
}

pub fn kind_name(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Mod => "mod",
        FileKind::Plugin => "plugin",
        FileKind::ServerJar => "server jar",
        FileKind::Modpack => "modpack",
        FileKind::Resourcepack => "resource pack",
        FileKind::Shader => "shader pack",
        FileKind::Datapack => "data pack",
        FileKind::World => "world",
        _ => "file of another kind",
    }
}

/// Where a kind goes, or why it does not go there.
fn folder(kind: FileKind, place: &Place) -> Outcome<PathBuf> {
    let no = |why: &str| Err(why.to_string());
    if matches!(kind, FileKind::ServerJar) {
        return no("a server jar is made a server: `rml server create <NAME> --jar <FILE>`");
    }
    if matches!(kind, FileKind::Modpack) {
        return no(
            "a modpack is installed: `rml instance install`, `rml modrinth install-mrpack` or `rml server install`",
        );
    }
    match place {
        Place::Directory(dir) => match kind {
            FileKind::Mod => Ok(dir.join("mods")),
            FileKind::Resourcepack => Ok(dir.join("resourcepacks")),
            FileKind::Shader => Ok(dir.join("shaderpacks")),
            FileKind::World => Ok(dir.join("saves")),
            FileKind::Plugin => no("plugins are for a server: add them with `--server <NAME>`"),
            FileKind::Datapack => no("data packs are added to a server: use `--server <NAME>`"),
            _ => no("it cannot be added"),
        },
        #[cfg(feature = "server")]
        _ => {
            let (servers, name) = server_of(place).ok_or("it cannot be added")??;
            let server = servers.get(name).map_err(error)?;
            match kind {
                FileKind::Mod | FileKind::Plugin => {
                    let wanted = if kind == FileKind::Mod {
                        "mods"
                    } else {
                        "plugins"
                    };
                    let content = server.content().map_err(error)?;
                    match content.map(|content| content.dir()) {
                        Some(dir) if dir == wanted => Ok(server.dir.join(dir)),
                        Some(dir) => Err(format!("server '{name}' loads {dir}, not {wanted}")),
                        None => Err(format!("nothing tells that server '{name}' loads {wanted}")),
                    }
                }
                FileKind::Datapack => {
                    let world = server.world_name().map_err(error)?;
                    Ok(server.dir.join(world).join("datapacks"))
                }
                FileKind::World => Err(format!(
                    "the world of a server is replaced with `rml server world import {name} <SOURCE>`"
                )),
                _ => no("a server takes no resource or shader packs"),
            }
        }
    }
}

/// Looks at `source` and says what adding it would do. Nothing is changed.
pub fn plan(source: &Path, place: &Place) -> Outcome<Plan> {
    if !source.exists() {
        return Err("there is no such file or folder".into());
    }
    let kinds = detect(source);
    if kinds.is_empty() {
        return Err("nothing tells what it is".into());
    }
    // The kinds that fit the place; else why the first does not
    let mut fits = Vec::new();
    let mut refused = None;
    for &kind in &kinds {
        match folder(kind, place) {
            Ok(folder) => fits.push((kind, folder)),
            Err(why) => refused = refused.or(Some(why)),
        }
    }
    // A pack for both is for the world of a server, and for the game else
    if fits.len() > 1 && fits.iter().any(|(kind, _)| *kind == FileKind::World) {
        fits.retain(|(kind, _)| *kind == FileKind::World);
    }
    if fits.len() > 1 {
        let names: Vec<&str> = fits.iter().map(|(kind, _)| kind_name(*kind)).collect();
        return Err(format!(
            "it could be a {}: add it with the command of the one it is",
            names.join(" or a ")
        ));
    }
    let Some((kind, folder)) = fits.pop() else {
        return Err(refused.unwrap_or_else(|| "it cannot be added".into()));
    };
    if kind != FileKind::World && !source.is_file() {
        return Err(format!(
            "a {} is added as a file, not a folder",
            kind_name(kind)
        ));
    }
    let name = match kind {
        FileKind::World => source.file_stem(),
        _ => source.file_name(),
    };
    let name = name
        .and_then(OsStr::to_str)
        .ok_or("its name cannot be read")?
        .to_string();
    let taken = |name: &str| folder.join(name).symlink_metadata().is_ok();
    let replaces = kind != FileKind::World && (taken(&name) || taken(&format!("{name}.disabled")));
    Ok(Plan {
        source: source.to_path_buf(),
        place: place.clone(),
        kinds,
        kind,
        folder,
        name,
        replaces,
    })
}

/// Copies `source` into `folder` as what the plan says, which never replaces.
fn copy(plan: &Plan, folder: &Path) -> Outcome<PathBuf> {
    let source = &plan.source;
    match plan.kind {
        FileKind::Mod => mods::add(source, folder).map_err(error),
        #[cfg(feature = "resman-plugins")]
        FileKind::Plugin => rmlib::extra::resman::plugins::add(source, folder).map_err(error),
        FileKind::Resourcepack => resourcepacks::add(source, folder).map_err(error),
        FileKind::Shader => shaders::add(source, folder).map_err(error),
        kind => Err(format!(
            "a {} cannot be added by this build",
            kind_name(kind)
        )),
    }
}

/// Puts the new file in the place of the one of its name, enabled or disabled,
/// which stays until the copy is complete and checked.
fn swap(plan: &Plan) -> Outcome<PathBuf> {
    let staging = tempfile::Builder::new()
        .prefix(".rml-add-")
        .tempdir_in(&plan.folder)
        .map_err(error)?;
    let made = copy(plan, staging.path())?;
    let target = plan.folder.join(&plan.name);
    std::fs::rename(made, &target).map_err(error)?;
    let disabled = plan.folder.join(format!("{}.disabled", plan.name));
    if disabled.symlink_metadata().is_ok() {
        std::fs::remove_file(disabled).map_err(error)?;
    }
    Ok(target)
}

/// Does what [`plan`] said and returns a line about it. A file that is there is
/// replaced only with `replace`.
pub fn carry_out(plan: Plan, replace: bool) -> Outcome<String> {
    if plan.replaces && !replace {
        return Err(format!(
            "{} is there already",
            super::text::clean(&plan.name)
        ));
    }
    #[cfg(feature = "server")]
    let mut note = "";
    #[cfg(not(feature = "server"))]
    let note = "";
    #[cfg(feature = "server")]
    let added = match server_of(&plan.place) {
        Some(found) => {
            let (servers, name) = found?;
            if matches!(plan.kind, FileKind::Mod | FileKind::Plugin) {
                servers.recover_content(name).map_err(error)?;
            }
            if servers.status(name).is_ok_and(|s| s.state.is_active()) {
                note = "; restart the server to apply it";
            }
            match plan.kind {
                FileKind::Datapack => {
                    if replace && plan.replaces {
                        return Err("a data pack is not replaced: remove it first".into());
                    }
                    let server = servers.get(name).map_err(error)?;
                    server.add_datapack(&plan.source).map_err(error)?.path
                }
                _ if plan.replaces => swap(&plan)?,
                _ => copy(&plan, &plan.folder)?,
            }
        }
        None => in_directory(&plan)?,
    };
    #[cfg(not(feature = "server"))]
    let added = in_directory(&plan)?;
    Ok(format!(
        "added the {} {}{note}",
        kind_name(plan.kind),
        super::text::clean(&added.display().to_string())
    ))
}

fn in_directory(plan: &Plan) -> Outcome<PathBuf> {
    if plan.kind == FileKind::World {
        #[cfg_attr(not(feature = "server"), allow(irrefutable_let_patterns))]
        let Place::Directory(dir) = &plan.place else {
            return Err("a world cannot be added there".into());
        };
        let world = Worlds::at(dir).import(&plan.source, None).map_err(error)?;
        return Ok(world.path);
    }
    if plan.replaces {
        swap(plan)
    } else {
        copy(plan, &plan.folder)
    }
}
