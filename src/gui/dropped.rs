//! What becomes of a file that is dropped on the window: what it is, told by what
//! is in it, and the page it was dropped on.

use std::path::{Path, PathBuf};

use rmlib::extra::instances::Instances;
use rmlib::extra::resman::{FileKind, detect};
use rmlib::extra::server::Servers;

use super::strings;
use super::widgets::feedback::Kind;
use crate::shared::adding::{self, Place, Plan};
use crate::shared::text::{clean, sanitize};
use crate::shared::{Outcome, error, file_name};

/// The page a file was dropped on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum At {
    Instance(String),
    Server(String),
    Other,
}

/// What is to be done with it.
#[derive(Clone, Debug)]
pub enum Sorted {
    Add(Plan),
    /// A world for this server, which replaces the one it has.
    World(String, String),
    /// Something that the import page takes.
    Import(String),
    /// A server jar, for a new server.
    Jar(String),
    Tell(Kind, String),
}

/// Looks at the file. Nothing is changed. `servers` stands in for those of the
/// configuration, in tests. To be called in the background.
pub fn sort(
    path: &str,
    at: &At,
    instances: impl FnOnce() -> Outcome<Instances>,
    servers: Option<PathBuf>,
) -> Sorted {
    look(path, at, instances, servers).unwrap_or_else(|e| Sorted::Tell(Kind::Error, clean(&e)))
}

fn look(
    path: &str,
    at: &At,
    instances: impl FnOnce() -> Outcome<Instances>,
    root: Option<PathBuf>,
) -> Outcome<Sorted> {
    let file = Path::new(path);
    let name = file_name(file);
    let tell = |text| Ok(Sorted::Tell(Kind::Warning, text));
    if !file.exists() {
        return tell(strings::not_there(&sanitize(path)));
    }
    let kinds = detect(file);
    let has = |kind| kinds.contains(&kind);
    let import = || Ok(Sorted::Import(path.to_string()));
    if has(FileKind::Modpack) {
        return import();
    }
    let content = kinds.iter().any(|k| *k != FileKind::ServerJar);
    if !content && has(FileKind::ServerJar) {
        return Ok(Sorted::Jar(path.to_string()));
    }
    let instances = instances();
    if !content {
        // What the import page always took, whatever it looks like
        let mrpack = file
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("mrpack"));
        if mrpack || instances.is_ok_and(|i| i.preview_prism(file).is_ok()) {
            return import();
        }
        return tell(strings::drop_unknown(&name));
    }
    if !has(FileKind::World) && !file.is_file() {
        // An instance of Prism may hold what looks like a pack
        if instances.is_ok_and(|i| i.preview_prism(file).is_ok()) {
            return import();
        }
        return tell(strings::drop_needs_file(&name));
    }
    let world = has(FileKind::World);
    let place = match at {
        At::Instance(instance) => {
            let takes = [
                FileKind::Mod,
                FileKind::Resourcepack,
                FileKind::Shader,
                FileKind::World,
            ];
            if !takes.into_iter().any(has) {
                return tell(strings::drop_for_server(&name));
            }
            if !world && has(FileKind::Resourcepack) && has(FileKind::Shader) {
                return tell(strings::drop_unclear(&name));
            }
            Place::Directory(instances?.get(instance).map_err(error)?.dir)
        }
        At::Server(server) => {
            let servers = match &root {
                Some(root) => Servers::at(root),
                None => Servers::load().map_err(error)?,
            };
            if world {
                if servers.status(server).is_ok_and(|s| s.state.is_active()) {
                    return tell(strings::drop_world_running(sanitize(server)));
                }
                return Ok(Sorted::World(server.clone(), path.to_string()));
            }
            let plugin = has(FileKind::Plugin);
            if has(FileKind::Mod) || plugin {
                let content = servers.get(server).and_then(|s| s.content());
                let wanted = content.map_err(error)?.map(|c| c.dir());
                let shown = sanitize(server);
                match wanted {
                    Some("mods") if !has(FileKind::Mod) => {
                        return tell(strings::drop_server_mods(shown, &name));
                    }
                    Some("plugins") if !plugin => {
                        return tell(strings::drop_server_plugins(shown, &name));
                    }
                    None => return tell(strings::drop_server_neither(shown, &name)),
                    _ => {}
                }
            } else if !has(FileKind::Datapack) {
                return tell(strings::drop_no_packs(&name));
            }
            match root {
                Some(root) => Place::ServerIn(root, server.clone()),
                None => Place::Server(server.clone()),
            }
        }
        At::Other => {
            if instances.is_ok_and(|i| i.preview_prism(file).is_ok()) {
                return import();
            }
            return tell(strings::drop_open_first(&name));
        }
    };
    let plan = adding::plan(file, &place)?;
    if plan.replaces && plan.kind == FileKind::Datapack {
        return tell(strings::drop_datapack_there(&name));
    }
    Ok(Sorted::Add(plan))
}
