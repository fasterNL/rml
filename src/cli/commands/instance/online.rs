//! Modpacks on Modrinth for `rml instance install` and `upgrade`.

use std::path::{Path, PathBuf};

use musutils::types::Status;
use rmlib::extra::instances::{Instances, download_pack_version, find_pack_version};
use rmlib::extra::modrinth::{Version, VersionType};
use tempfile::TempDir;

use crate::cli::text::sanitize;

/// Deletes the `.mrpack` when dropped. Drop it before `fail`, which ends the program
/// at once.
pub struct Downloaded {
    pub archive: PathBuf,
    _dir: TempDir,
}

#[cfg(feature = "curseforge")]
impl Downloaded {
    /// An archive in `dir`, or one of the player.
    pub fn at(archive: PathBuf, dir: TempDir) -> Self {
        Self { archive, _dir: dir }
    }
}

/// Else `pack` is the name of a modpack on Modrinth or CurseForge.
pub fn is_file(pack: &Path) -> bool {
    pack.is_file()
        || pack.components().count() != 1
        || pack
            .extension()
            .is_some_and(|e| e == "mrpack" || (cfg!(feature = "curseforge") && e == "zip"))
}

pub fn kinds(channel: VersionType) -> &'static str {
    match channel {
        VersionType::Release => "release",
        VersionType::Beta => "release or beta",
        VersionType::Alpha => "version",
    }
}

/// Errors can hold what Modrinth said.
pub fn fail(error: impl std::fmt::Display) -> ! {
    let text = error.to_string();
    let lines: Vec<String> = text.lines().map(sanitize).collect();
    crate::cli::fail(lines.join("\n"))
}

pub async fn download(version: &Version) -> Downloaded {
    let file = version.primary_file().map_or("", |file| &file.filename);
    eprintln!(
        "{}: downloading {}",
        Status::Task.for_stderr(),
        sanitize(file)
    );
    let dir = tempfile::tempdir().unwrap_or_else(|e| crate::cli::fail(e));
    match download_pack_version(version, dir.path()).await {
        Ok(archive) => Downloaded { archive, _dir: dir },
        Err(e) => {
            drop(dir);
            fail(e)
        }
    }
}

/// The version that `upgrade` takes; `None` if there is no newer one.
pub async fn update(
    instances: &Instances,
    name: &str,
    wanted: Option<&str>,
    channel: VersionType,
) -> Option<Version> {
    let found = instances
        .pack_update(name, channel)
        .await
        .unwrap_or_else(|e| fail(e));
    if let Some(wanted) = wanted {
        let version = find_pack_version(&found.current.project_id, Some(wanted), channel).await;
        return Some(version.unwrap_or_else(|e| fail(e)));
    }
    if let Some(later) = &found.later_minecraft {
        eprintln!(
            "{}: there is {number} for Minecraft {}: --version {number} takes it",
            Status::Inf.for_stderr(),
            sanitize(&later.game_versions.join(", ")),
            number = sanitize(&later.version_number)
        );
    }
    if found.update.is_none() {
        println!(
            "'{name}' has {}; there is no newer {} for Minecraft {}",
            sanitize(&found.current.version_number),
            kinds(channel),
            found.minecraft
        );
    }
    found.update
}
