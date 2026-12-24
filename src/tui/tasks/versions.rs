//! Minecraft versions, mod loaders and Java on this computer and elsewhere.

use std::path::{Component, Path};

use rmlib::core::config::Paths;
use rmlib::core::java::{JavaKind, available_java};

use super::super::app::{JavaRow, LoaderRow, Outcome, VersionRow};
use super::super::text::{clean, sanitize};
use super::error;

/// Ids of the versions in `dir`, the newest first as far as the numbers tell.
pub fn installed(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok()?;
            entry
                .path()
                .join(format!("{id}.json"))
                .is_file()
                .then_some(id)
        })
        .collect();
    found.sort_by_cached_key(|id| std::cmp::Reverse(numbers(id)));
    found
}

fn numbers(id: &str) -> (Vec<u32>, String) {
    let parts = id.split(|c: char| !c.is_ascii_digit());
    let numbers = parts.filter_map(|p| p.parse().ok()).collect();
    (numbers, id.to_string())
}

/// Releases of `loader` installed for this Minecraft version.
fn releases(versions: &Path, loader: &str, id: &str) -> Vec<String> {
    let dir = versions.join("modloaders").join(loader).join(id);
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            // Fabric and Quilt keep a file, NeoForge a directory with one
            match name.strip_suffix(".json") {
                Some(release) => Some(release.to_string()),
                None => entry
                    .path()
                    .join(format!("{name}.json"))
                    .is_file()
                    .then_some(name),
            }
        })
        .collect()
}

pub fn installed_loaders(versions: &Path, id: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (loader, title) in [
        ("fabric", "Fabric"),
        ("quilt", "Quilt"),
        ("neoforge", "NeoForge"),
    ] {
        for release in releases(versions, loader, id) {
            found.push(sanitize(&format!("{title} {release}")));
        }
    }
    found.sort();
    found
}

/// Every version, marked if installed; without the network only the installed.
pub async fn game_versions(offline: bool) -> Outcome<(Vec<VersionRow>, Option<String>)> {
    let list = if offline {
        Err("offline session: only installed versions".to_string())
    } else {
        rmlib::core::version::fetch_list()
            .await
            .map_err(|e| error(format!("only installed versions: {e}")))
    };
    let (remote, note) = match list {
        Ok(remote) => (remote, None),
        Err(e) => (Vec::new(), Some(e)),
    };
    let work = move || {
        let dir = Paths::load().map_err(error)?.versions_pathbuf();
        let mut here = installed(&dir);
        let row = |id: String, kind: &str, date: &str, installed: bool| VersionRow {
            loaders: if installed {
                installed_loaders(&dir, &id)
            } else {
                Vec::new()
            },
            id,
            kind: sanitize(kind),
            date: sanitize(date.get(..10).unwrap_or(date)),
            installed,
        };
        let mut rows = Vec::new();
        for version in &remote {
            let text = |key: &str| version[key].as_str().unwrap_or("");
            let id = sanitize(text("id"));
            let at = here.iter().position(|h| *h == id);
            if let Some(at) = at {
                here.remove(at);
            }
            rows.push(row(id, text("type"), text("releaseTime"), at.is_some()));
        }
        // Not in the list of Mojang
        let own: Vec<VersionRow> = here.into_iter().map(|id| row(id, "", "", true)).collect();
        rows.splice(0..0, own);
        Ok((rows, note))
    };
    tokio::task::spawn_blocking(work).await.map_err(error)?
}

pub async fn loader_versions(loader: &str, id: &str, offline: bool) -> Outcome<Vec<LoaderRow>> {
    let dir = Paths::load().map_err(error)?.versions_pathbuf();
    let mut here = releases(&dir, loader, id);
    let remote = if offline {
        Vec::new()
    } else {
        fetch(loader, id).await?
    };
    let mut rows: Vec<LoaderRow> = Vec::new();
    for version in remote {
        let version = sanitize(&version);
        let at = here.iter().position(|h| *h == version);
        if let Some(at) = at {
            here.remove(at);
        }
        rows.push(LoaderRow {
            version,
            installed: at.is_some(),
        });
    }
    let own = here.into_iter().map(|version| LoaderRow {
        version,
        installed: true,
    });
    rows.splice(0..0, own);
    Ok(rows)
}

async fn fetch(loader: &str, id: &str) -> Outcome<Vec<String>> {
    let _ = id;
    match loader {
        #[cfg(feature = "fabric")]
        "fabric" => rmlib::extra::fabric::fetch_list(id).await.map_err(error),
        #[cfg(feature = "quilt")]
        "quilt" => rmlib::extra::quilt::fetch_list(id).await.map_err(error),
        #[cfg(feature = "neoforge")]
        "neoforge" => rmlib::extra::neoforge::fetch_list(id).await.map_err(error),
        _ => Err(format!("this build has no {loader}")),
    }
}

pub fn java() -> Outcome<Vec<JavaRow>> {
    let dir = Paths::load().map_err(error)?.runtime_pathbuf();
    Ok(available_java(&dir)
        .into_iter()
        .map(|java| JavaRow {
            name: java.name,
            version: clean(&java.version),
            managed: java.kind == JavaKind::Managed,
            path: clean(&java.executable.display().to_string()),
        })
        .collect())
}

/// Removes a version and the loaders installed for it. Libraries and assets are
/// shared: `rml clean` removes what nothing needs.
pub fn remove(id: &str) -> Outcome<String> {
    let versions = Paths::load().map_err(error)?.versions_pathbuf();
    remove_in(&versions, id)
}

pub fn remove_in(versions: &Path, id: &str) -> Outcome<String> {
    let mut parts = Path::new(id).components();
    if !matches!((parts.next(), parts.next()), (Some(Component::Normal(p)), None) if p == id)
        || id == "modloaders"
    {
        return Err("not the name of a version".into());
    }
    let dir = versions.join(id);
    // Never through a link, and nothing that is not a version
    let real = |dir: &Path| dir.symlink_metadata().is_ok_and(|m| m.is_dir());
    if !real(&dir) || !dir.join(format!("{id}.json")).is_file() {
        return Err(format!("{id} is not installed"));
    }
    std::fs::remove_dir_all(&dir).map_err(error)?;
    for loader in ["fabric", "quilt", "neoforge"] {
        let dir = versions.join("modloaders").join(loader).join(id);
        if real(&dir) {
            std::fs::remove_dir_all(&dir).map_err(error)?;
        }
    }
    Ok(format!("removed {id}; `rml clean` frees its libraries"))
}
