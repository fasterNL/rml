//! `rml server install`: a server from a `.mrpack`.

use std::io::IsTerminal;
use std::path::PathBuf;

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::ServerError;

#[derive(Args, Debug)]
pub struct InstallArgs {
    #[arg(
        value_name = "FILE.mrpack",
        help = "A Modrinth modpack",
        add = ArgValueCompleter::new(crate::cli::completion::mrpack_files)
    )]
    pub archive: PathBuf,

    #[arg(long, help = "Name of the new server (default: that of the pack)")]
    pub name: Option<String>,

    #[arg(
        long,
        help = "Accept the Minecraft EULA (https://aka.ms/MinecraftEULA) without being asked"
    )]
    pub accept_eula: bool,
}

pub async fn handle(args: InstallArgs) {
    let servers = super::servers();
    let archive = musutils::fs::expand(&args.archive);
    if !archive.is_file() {
        crate::cli::fail(format!("no such file: {}", archive.display()));
    }
    // Not after the question
    if let Some(name) = &args.name
        && servers.get(name).is_ok()
    {
        super::fail(ServerError::AlreadyExists(name.clone()));
    }
    super::ask_eula(args.accept_eula);

    let show_progress = std::io::stderr().is_terminal();
    let imported = servers
        .import_mrpack(&archive, args.name.as_deref(), |done, total| {
            if show_progress {
                eprint!("\r{done}/{total} files of the pack");
                if done == total {
                    eprintln!();
                }
            }
        })
        .await
        .unwrap_or_else(|e| super::fail(e));
    let server = imported.server;
    let installed = match server.accept_eula() {
        Ok(()) => super::launch::install(&servers, &server.name).await,
        failed => failed,
    };
    if let Err(e) = installed {
        // It was never started: there is nothing in it to lose
        let _ = servers.delete(&server.name);
        super::fail(e);
    }
    println!(
        "{}: created '{}' (Minecraft {}, {} files of the pack) in {}; start it with `rml server start {}`",
        Status::Ok.as_colored_str(),
        super::shown(&server.name),
        super::shown(&server.config.version_id),
        imported.files,
        super::shown(&server.dir.display().to_string()),
        super::shown(&super::word(&server.name)),
    );
    super::warn_if_open(&server);
}
