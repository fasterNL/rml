pub mod backup;
pub mod backups;
pub mod import;
pub mod list;
pub mod restore;

use std::cell::Cell;
use std::io::IsTerminal;
use std::path::PathBuf;

use clap::{Args, Subcommand};
use musutils::types::Status;
use rmlib::extra::resman::worlds::{BackupInfo, Recovery, WorldProgress, Worlds};

use crate::cli::text::{printable, sanitize};

#[derive(Args, Debug, Clone)]
pub struct WorldsArgs {
    #[command(subcommand)]
    pub subcommand: WorldCommands,
}

/// Whose `saves` to work on: an instance, a directory, or the default game directory.
#[derive(Args, Debug, Clone)]
pub struct Target {
    #[cfg(feature = "instances")]
    #[arg(
        long = "instance-name",
        value_name = "NAME",
        conflicts_with = "game_path",
        help = "Worlds of this instance",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance_name: Option<String>,

    #[arg(
        long = "game-path",
        value_name = "DIR",
        help = "Game directory (worlds are read from <DIR>/saves)"
    )]
    pub game_path: Option<PathBuf>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum WorldCommands {
    /// List the worlds
    List(list::ListArgs),
    /// Back up one world or all of them
    Backup(backup::BackupArgs),
    /// Put a backup back
    Restore(restore::RestoreArgs),
    /// List the backups
    Backups(backups::BackupsArgs),
    /// Copy a world from a folder or a zip file into the worlds
    Import(import::ImportArgs),
}

pub fn handle(command: WorldCommands) {
    match command {
        WorldCommands::List(args) => list::handle(args),
        WorldCommands::Backup(args) => backup::handle(args),
        WorldCommands::Restore(args) => restore::handle(args),
        WorldCommands::Backups(args) => backups::handle(args),
        WorldCommands::Import(args) => import::handle(args),
    }
}

struct Opened {
    worlds: Worlds,
    game_dir: PathBuf,
    /// The instance or the directory, for messages.
    label: String,
}

fn open(target: &Target) -> Opened {
    #[cfg(feature = "instances")]
    let (game_dir, label) = match &target.instance_name {
        Some(name) => {
            let instance = crate::cli::commands::instance::instances()
                .get(name)
                .unwrap_or_else(|e| crate::cli::fail(e));
            (instance.dir, format!("'{}'", instance.name))
        }
        None => directory(target),
    };
    #[cfg(not(feature = "instances"))]
    let (game_dir, label) = directory(target);
    let worlds = Worlds::at(&game_dir);
    report_recovery(&worlds.recover());
    Opened {
        worlds,
        game_dir,
        label,
    }
}

fn directory(target: &Target) -> (PathBuf, String) {
    let dir =
        super::game_directory(target.game_path.as_deref()).unwrap_or_else(|e| crate::cli::fail(e));
    let label = printable(dir.display());
    (dir, label)
}

/// What was done about a backup or restore that had been killed.
pub fn report_recovery(recovery: &Recovery) {
    for name in &recovery.restored {
        eprintln!(
            "{}: an interrupted restore had moved world '{}' away: it is back",
            Status::Warn.for_stderr(),
            sanitize(name)
        );
    }
    for path in &recovery.kept {
        eprintln!(
            "{}: an interrupted restore left a world without a backup in {}: move it back or delete it yourself",
            Status::Warn.for_stderr(),
            printable(path.display())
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

/// Shows on a terminal how far a backup or a restore is.
#[derive(Default)]
pub(crate) struct Percent {
    shown: Cell<Option<u8>>,
}

impl Percent {
    pub(crate) fn of(what: std::fmt::Arguments<'_>) -> Self {
        // A line of its own: a name can be longer than the terminal is wide
        if std::io::stderr().is_terminal() {
            eprintln!("{}: {what}", Status::Task.for_stderr());
        }
        Self::default()
    }

    pub(crate) fn show(&self, progress: WorldProgress) {
        let percent = Some(progress.percent());
        if std::io::stderr().is_terminal() && self.shown.replace(percent) != percent {
            eprint!("\r{:>3}%", progress.percent());
        }
    }
}

impl Drop for Percent {
    fn drop(&mut self) {
        if self.shown.take().is_some() {
            eprintln!();
        }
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
