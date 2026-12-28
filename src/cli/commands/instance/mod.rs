#[cfg(all(
    feature = "modrinth",
    any(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders",
        feature = "server"
    )
))]
pub mod check_upgrades;
pub mod clone;
pub mod create;
#[cfg(feature = "curseforge")]
mod curseforge;
pub mod delete;
pub mod edit;
#[cfg(feature = "modrinth")]
pub mod export;
pub mod import;
#[cfg(feature = "modrinth")]
pub mod install;
pub mod list;
#[cfg(feature = "modrinth")]
mod online;
#[cfg(feature = "modrinth")]
pub mod pack;
pub mod playtime;
mod preview;
pub mod rename;
pub mod shortcut;
pub mod show;
pub mod snapshot;
mod stored;

use std::path::PathBuf;

use clap::Subcommand;
use musutils::types::Status;
use rmlib::extra::instances::{Instance, InstanceError, Instances};

use crate::cli::text::{printable, sanitize};

#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
pub enum InstanceCommands {
    /// Create an instance; the game is installed by the first `rml run`
    Create(create::CreateArgs),
    /// List instances
    List(list::ListArgs),
    /// Show the settings of an instance
    Show(show::ShowArgs),
    /// Change or unset settings of an instance
    Edit(edit::EditArgs),
    /// Copy an instance with its worlds and mods
    Clone(clone::CloneArgs),
    /// Give an instance another name
    Rename(rename::RenameArgs),
    /// Delete an instance and everything in it
    Delete(delete::DeleteArgs),
    #[cfg(feature = "modrinth")]
    /// Create an instance from a modpack: a file, or one by the name in its address
    Install(install::InstallArgs),
    #[cfg(feature = "modrinth")]
    /// Bring an instance to another version of its modpack
    Upgrade(pack::UpgradeArgs),
    #[cfg(feature = "modrinth")]
    /// Bring back files of the modpack that an instance lost
    Repair(pack::RepairArgs),
    #[cfg(all(
        feature = "modrinth",
        any(
            feature = "resman-mods",
            feature = "resman-resourcepacks",
            feature = "resman-shaders",
            feature = "server"
        )
    ))]
    /// Check every instance for newer mods or packs
    CheckUpgrades(check_upgrades::CheckUpgradesArgs),
    /// Save the mods, settings and packs of an instance
    Snapshot(snapshot::SnapshotArgs),
    /// List the snapshots of an instance
    Snapshots(snapshot::SnapshotsArgs),
    /// Delete a snapshot
    SnapshotDelete(snapshot::DeleteSnapshotArgs),
    /// Restore an instance to a snapshot
    Rollback(snapshot::RollbackArgs),
    #[cfg(feature = "modrinth")]
    /// Write an instance as a Modrinth .mrpack file
    Export(export::ExportArgs),
    /// Create an instance from a Prism Launcher or MultiMC one
    Import(import::ImportArgs),
    /// Add an instance to the application menu (Linux and BSD)
    Shortcut(shortcut::ShortcutArgs),
    /// Show how long instances were played
    Playtime(playtime::PlaytimeArgs),
}

pub async fn handle(command: InstanceCommands) {
    match command {
        InstanceCommands::Create(args) => create::handle(args),
        InstanceCommands::List(args) => list::handle(args),
        InstanceCommands::Show(args) => show::handle(args),
        InstanceCommands::Edit(args) => edit::handle(args),
        InstanceCommands::Clone(args) => clone::handle(args),
        InstanceCommands::Rename(args) => rename::handle(args),
        InstanceCommands::Delete(args) => delete::handle(args),
        #[cfg(feature = "modrinth")]
        InstanceCommands::Install(args) => install::handle(args).await,
        #[cfg(feature = "modrinth")]
        InstanceCommands::Upgrade(args) => pack::upgrade(args).await,
        #[cfg(feature = "modrinth")]
        InstanceCommands::Repair(args) => pack::repair(args).await,
        #[cfg(all(
            feature = "modrinth",
            any(
                feature = "resman-mods",
                feature = "resman-resourcepacks",
                feature = "resman-shaders",
                feature = "server"
            )
        ))]
        InstanceCommands::CheckUpgrades(args) => check_upgrades::handle(args).await,
        InstanceCommands::Snapshot(args) => snapshot::create(args),
        InstanceCommands::Snapshots(args) => snapshot::list(args),
        InstanceCommands::SnapshotDelete(args) => snapshot::delete(args),
        InstanceCommands::Rollback(args) => snapshot::rollback(args),
        #[cfg(feature = "modrinth")]
        InstanceCommands::Export(args) => export::handle(args).await,
        InstanceCommands::Import(args) => import::handle(args),
        InstanceCommands::Shortcut(args) => shortcut::handle(args),
        InstanceCommands::Playtime(args) => playtime::handle(args),
    }
}

pub fn instances() -> Instances {
    Instances::load().unwrap_or_else(|e| crate::cli::fail(e))
}

/// A runtime name or a command stays as written; a relative path would depend on the
/// directory `rml run` is started from, so it is made absolute.
pub fn java_setting(java: PathBuf) -> PathBuf {
    if java.components().count() > 1 {
        musutils::fs::expand(java)
    } else {
        java
    }
}

/// Stores the choice and says what it could not change.
fn set_icon(instances: &Instances, name: &str, icon: Option<&str>) -> Result<(), InstanceError> {
    if let Some(e) = instances.set_icon(name, icon)?.shortcut_error {
        eprintln!(
            "{}: the icon is saved, but a shortcut keeps the old one: {}",
            Status::Warn.for_stderr(),
            printable(e)
        );
    }
    Ok(())
}

/// Adds the chosen icon to what [`json`] gave; nothing if there is none.
fn add_icon(instances: &Instances, name: &str, json: &mut serde_json::Value) {
    if let Ok(Some(icon)) = instances.icon(name) {
        json["config"]["icon"] = icon.into();
    }
}

/// How many files of its modpack the instance waits for.
#[cfg_attr(not(feature = "curseforge"), allow(unused_variables))]
pub fn awaited(instances: &Instances, name: &str) -> usize {
    #[cfg(feature = "curseforge")]
    return instances.awaited_files(name).len();
    #[cfg(not(feature = "curseforge"))]
    0
}

pub fn finish(name: &str) -> String {
    let name = super::run::quoted(name);
    format!("run `rml instance repair {name} --downloads`")
}

fn add_awaited(instances: &Instances, name: &str, json: &mut serde_json::Value) {
    match awaited(instances, name) {
        0 => {}
        waits => json["awaited_files"] = waits.into(),
    }
}

pub fn summary(instance: &Instance) -> String {
    // A modpack chooses both versions
    let version = sanitize(instance.config.version_id.as_deref().unwrap_or("-"));
    match instance.loader() {
        Some((loader, release)) => {
            format!("Minecraft {version}, {loader} {}", sanitize(release))
        }
        None => format!("Minecraft {version}"),
    }
}

pub fn json(instance: &Instance) -> serde_json::Value {
    let mut config = serde_json::Map::new();
    let c = &instance.config;
    for (key, value) in [
        ("version_id", serde_json::json!(c.version_id)),
        ("fabric", serde_json::json!(c.fabric)),
        ("quilt", serde_json::json!(c.quilt)),
        ("neoforge", serde_json::json!(c.neoforge)),
        ("forge", serde_json::json!(c.forge)),
        ("ram", serde_json::json!(c.ram)),
        ("java", serde_json::json!(c.java)),
        ("username", serde_json::json!(c.username)),
        ("profile", serde_json::json!(c.profile)),
        ("ely", serde_json::json!(c.ely)),
        ("betafix", serde_json::json!(c.betafix)),
        ("jvm_args", serde_json::json!(c.jvm_args)),
        ("game_args", serde_json::json!(c.game_args)),
        ("versions", serde_json::json!(c.versions)),
        ("assets", serde_json::json!(c.assets)),
        ("libs", serde_json::json!(c.libs)),
        ("spawn_path", serde_json::json!(c.spawn_path)),
        ("auth_path", serde_json::json!(c.auth_path)),
    ] {
        if !value.is_null() {
            config.insert(key.into(), value);
        }
    }
    serde_json::json!({
        "name": instance.name,
        "path": instance.dir,
        "config": config,
        "pack": instance.pack.as_ref().map(|p| serde_json::json!({"name": p.name, "version": p.version})),
    })
}
