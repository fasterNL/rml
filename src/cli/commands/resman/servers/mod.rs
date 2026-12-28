pub mod add;
pub mod list;
pub mod remove;

use std::path::PathBuf;

use clap::{Args, Subcommand};
use rmlib::extra::resman::servers::Servers;

use crate::cli::text::{printable, sanitize};

#[derive(Args, Debug, Clone)]
pub struct ServersArgs {
    #[command(subcommand)]
    pub subcommand: ServerCommands,
}

/// Whose `servers.dat` to work on: an instance, a directory, or the default game directory.
#[derive(Args, Debug, Clone)]
pub struct Target {
    #[cfg(feature = "instances")]
    #[arg(
        long = "instance-name",
        value_name = "NAME",
        conflicts_with = "game_path",
        help = "Server list of this instance",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance_name: Option<String>,

    #[arg(
        long = "game-path",
        value_name = "DIR",
        help = "Game directory (the list is <DIR>/servers.dat)"
    )]
    pub game_path: Option<PathBuf>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ServerCommands {
    /// List the multiplayer servers
    List(list::ListArgs),
    /// Add a server to the list
    Add(add::AddArgs),
    /// Remove a server from the list
    Remove(remove::RemoveArgs),
}

pub fn handle(command: ServerCommands) {
    match command {
        ServerCommands::List(args) => list::handle(args),
        ServerCommands::Add(args) => add::handle(args),
        ServerCommands::Remove(args) => remove::handle(args),
    }
}

/// The server list of the target, and the instance or directory for messages.
fn open_target(target: &Target) -> (Servers, String) {
    #[cfg(feature = "instances")]
    if let Some(name) = &target.instance_name {
        let instance = crate::cli::commands::instance::instances()
            .get(name)
            .unwrap_or_else(|e| crate::cli::fail(e));
        return (Servers::of(&instance), format!("'{}'", instance.name));
    }
    let dir =
        super::game_directory(target.game_path.as_deref()).unwrap_or_else(|e| crate::cli::fail(e));
    let label = printable(dir.display());
    (Servers::at(dir), label)
}

/// Text of the file, made safe for a terminal line.
fn shown(text: &str) -> String {
    sanitize(&text.replace(char::is_control, "\u{fffd}"))
}
