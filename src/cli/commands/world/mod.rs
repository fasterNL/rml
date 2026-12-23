pub mod backup;
pub mod backups;
pub mod list;
pub mod restore;

use clap::Subcommand;
use musutils::types::Status;
use rmlib::extra::instances::Instance;
use rmlib::extra::instances::worlds::{BackupInfo, Recovery, Worlds};

#[derive(Subcommand)]
pub enum WorldCommands {
    /// List the worlds of an instance
    List(list::ListArgs),
    /// Back up one world or all of them
    Backup(backup::BackupArgs),
    /// Put a backup back
    Restore(restore::RestoreArgs),
    /// List the backups of an instance
    Backups(backups::BackupsArgs),
}

pub fn handle(command: WorldCommands) {
    match command {
        WorldCommands::List(args) => list::handle(args),
        WorldCommands::Backup(args) => backup::handle(args),
        WorldCommands::Restore(args) => restore::handle(args),
        WorldCommands::Backups(args) => backups::handle(args),
    }
}

fn open(name: &str) -> (Instance, Worlds) {
    let instance = super::instance::instances()
        .get(name)
        .unwrap_or_else(|e| crate::cli::fail(e));
    let worlds = Worlds::of(&instance);
    report_recovery(&worlds.recover());
    (instance, worlds)
}

/// What was done about a backup or restore that had been killed.
pub fn report_recovery(recovery: &Recovery) {
    for name in &recovery.restored {
        eprintln!(
            "{}: an interrupted restore had moved world '{name}' away: it is back",
            Status::Warn.for_stderr()
        );
    }
    for path in &recovery.kept {
        eprintln!(
            "{}: an interrupted restore left a world without a backup in {}: move it back or delete it yourself",
            Status::Warn.for_stderr(),
            path.display()
        );
    }
    if !recovery.removed.is_empty() {
        eprintln!(
            "{}: removed {} leftovers of interrupted world operations",
            Status::Inf.for_stderr(),
            recovery.removed.len()
        );
    }
}

fn size(bytes: u64) -> String {
    let mib = bytes as f64 / (1024.0 * 1024.0);
    if mib >= 1024.0 {
        format!("{:.1} GiB", mib / 1024.0)
    } else if mib >= 1.0 {
        format!("{mib:.1} MiB")
    } else {
        format!("{} KiB", bytes.div_ceil(1024))
    }
}

fn seconds(time: std::time::SystemTime) -> u64 {
    time.duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn backup_json(backup: &BackupInfo) -> serde_json::Value {
    serde_json::json!({
        "id": backup.id,
        "world": backup.world,
        "path": backup.path,
        "size": backup.size,
        "created": seconds(backup.created),
        "reason": backup.reason.as_str(),
    })
}
