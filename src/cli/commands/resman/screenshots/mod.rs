pub mod list;
pub mod open;
pub mod remove;

use std::path::PathBuf;

use clap::{Args, Subcommand};
use rmlib::extra::resman::screenshots::Screenshots;

use crate::cli::text::printable;

#[derive(Args, Debug, Clone)]
pub struct ScreenshotsArgs {
    #[command(subcommand)]
    pub subcommand: ScreenshotCommands,
}

/// Whose `screenshots` to work on: an instance, a directory, or the default game directory.
#[derive(Args, Debug, Clone)]
pub struct Target {
    #[cfg(feature = "instances")]
    #[arg(
        long = "instance-name",
        value_name = "NAME",
        conflicts_with = "game_path",
        help = "Screenshots of this instance",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance_name: Option<String>,

    #[arg(
        long = "game-path",
        value_name = "DIR",
        help = "Game directory (screenshots are read from <DIR>/screenshots)"
    )]
    pub game_path: Option<PathBuf>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ScreenshotCommands {
    /// List the screenshots, newest first
    List(list::ListArgs),
    /// Open a screenshot in the system's viewer
    Open(open::OpenArgs),
    /// Delete screenshots for good
    Remove(remove::RemoveArgs),
}

pub fn handle(command: ScreenshotCommands) {
    match command {
        ScreenshotCommands::List(args) => list::handle(args),
        ScreenshotCommands::Open(args) => open::handle(args),
        ScreenshotCommands::Remove(args) => remove::handle(args),
    }
}

/// The screenshots of the target, and the instance or directory for messages.
fn open_target(target: &Target) -> (Screenshots, String) {
    #[cfg(feature = "instances")]
    if let Some(name) = &target.instance_name {
        let instance = crate::cli::commands::instance::instances()
            .get(name)
            .unwrap_or_else(|e| crate::cli::fail(e));
        return (Screenshots::of(&instance), format!("'{}'", instance.name));
    }
    let dir =
        super::game_directory(target.game_path.as_deref()).unwrap_or_else(|e| crate::cli::fail(e));
    let label = printable(dir.display());
    (Screenshots::at(dir), label)
}

fn size(bytes: u64) -> String {
    let mib = bytes as f64 / (1024.0 * 1024.0);
    if mib >= 1.0 {
        format!("{mib:.1} MiB")
    } else {
        format!("{} KiB", bytes.div_ceil(1024))
    }
}

fn seconds(time: std::time::SystemTime) -> u64 {
    time.duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
