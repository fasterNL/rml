//! `rml server world`.

use std::io::{IsTerminal, Write};
use std::path::PathBuf;

use clap::{Args, Subcommand, ValueHint};
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::ServerError;

#[derive(Subcommand, Debug)]
pub enum WorldCommands {
    /// Replace the world with one from a folder or a zip file
    Import(ImportArgs),
}

#[derive(Args, Debug)]
pub struct ImportArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(
        value_name = "SOURCE",
        value_hint = ValueHint::AnyPath,
        help = "A world folder, or a zip file of one (a backup too)"
    )]
    pub source: PathBuf,

    #[arg(
        long,
        help = "Also a world of a newer Minecraft version, which may damage it"
    )]
    pub allow_newer: bool,

    #[arg(short, long, help = "Replace the world without asking")]
    pub yes: bool,
}

pub async fn handle(command: WorldCommands) {
    let WorldCommands::Import(args) = command;
    let servers = super::servers();
    let server = servers.get(&args.name).unwrap_or_else(|e| super::fail(e));
    // Not after the question
    if super::is_running(&servers, &args.name) {
        super::fail(ServerError::Refused(format!(
            "server '{}' is running: stop it first",
            args.name
        )));
    }
    let source = musutils::fs::expand(&args.source);
    if !source.exists() {
        crate::cli::fail(format!("no such file or folder: {}", source.display()));
    }
    let world = server.world_name().unwrap_or_else(|e| super::fail(e));
    if !args.yes && server.dir.join(&world).is_dir() {
        if !std::io::stdin().is_terminal() {
            crate::cli::fail("not a terminal: pass --yes to replace the world");
        }
        eprint!(
            "Replace the world of '{}' with {}? It is backed up first. [y/N] ",
            args.name,
            super::shown(&source.display().to_string())
        );
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        if std::io::stdin().read_line(&mut answer).is_err()
            || !matches!(answer.trim(), "y" | "Y" | "yes")
        {
            crate::cli::fail("not imported");
        }
    }
    let done = match servers
        .import_world(&args.name, &source, args.allow_newer)
        .await
    {
        Ok(done) => done,
        Err(e @ ServerError::NewerWorld { .. }) => crate::cli::fail(format!(
            "{}\npass --allow-newer to import it anyway",
            super::shown(&e.to_string())
        )),
        Err(e) => super::fail(e),
    };
    for path in &done.skipped {
        super::warn(format!(
            "not copied (a link or special file): {}",
            super::shown(&path.display().to_string())
        ));
    }
    if let Some(backup) = &done.backup {
        println!(
            "{}: the replaced world is backup {}",
            Status::Inf.as_colored_str(),
            backup.id
        );
    }
    if !done.version_checked {
        super::warn("it could not be told whether the world is of a newer version than the server");
    }
    println!(
        "{}: '{}' has the world of {}",
        Status::Ok.as_colored_str(),
        args.name,
        super::shown(&source.display().to_string())
    );
}
