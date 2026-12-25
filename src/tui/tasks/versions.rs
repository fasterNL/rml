//! Minecraft versions, mod loaders and Java on this computer and elsewhere.

use std::path::Path;

use rmlib::core::config::Paths;
use rmlib::core::java::{JavaKind, available_java, java_major};
use rmlib::core::version::{VersionError, remove_version};

use super::super::app::{JavaRow, LoaderRow, Outcome, VersionRow};
use super::super::text::{clean, sanitize};
use super::error;
pub use crate::shared::versions::{installed, installed_loaders, releases};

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
    remove_version(versions, id).map_err(|e| match e {
        VersionError::NotFound(_) => format!("{} is not installed", clean(id)),
        e => error(e),
    })?;
    Ok(format!("removed {id}; `rml clean` frees its libraries"))
}

/// The Java major version this version runs on.
pub async fn java_needed(id: &str) -> Outcome<u32> {
    let dir = Paths::load().map_err(error)?.versions_pathbuf();
    java_major(&dir, id).await.map_err(error)
}
