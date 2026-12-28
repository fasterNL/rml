use std::io::IsTerminal;
use std::path::PathBuf;

use clap::Args;
use musutils::types::Status;
use rmlib::extra::instances::{InstanceError, Instances, find_pack_version};

use super::online::{self, Downloaded};
use crate::cli::commands::modrinth::ReleaseType;
use crate::cli::text::sanitize;
#[cfg(feature = "discord")]
use crate::shared::discord;

#[derive(Args, Debug)]
pub struct InstallArgs {
    #[arg(
        value_name = "MODPACK",
        help = "Path to a .mrpack file, or a modpack on Modrinth by the name in its address"
    )]
    pub archive: PathBuf,

    #[arg(long, help = "Instance name (default: the name of the pack)")]
    pub name: Option<String>,

    #[arg(
        long,
        value_name = "V",
        help = "Number or id of the version on Modrinth (default: the newest)"
    )]
    pub version: Option<String>,

    #[arg(
        long,
        value_enum,
        conflicts_with = "version",
        help = "Least stable releases to take from Modrinth (default: release)"
    )]
    pub channel: Option<ReleaseType>,

    #[arg(long, help = "Only show what would be made")]
    pub check: bool,

    #[arg(short, long, requires = "check", help = "With --check: print JSON")]
    pub json: bool,
}

async fn from_modrinth(instances: &Instances, args: &InstallArgs) -> Option<Downloaded> {
    if online::is_file(&args.archive) {
        if args.version.is_some() || args.channel.is_some() {
            crate::cli::fail(
                "--version and --channel are for a modpack on Modrinth, not for a file",
            );
        }
        return None;
    }
    // A name that cannot be used must not cost a download
    let name = args.name.as_deref().filter(|_| !args.check);
    match name.map(|name| instances.get(name)) {
        None | Some(Err(InstanceError::NotFound(_))) => {}
        Some(Ok(taken)) => crate::cli::fail(InstanceError::AlreadyExists(taken.name)),
        Some(Err(e)) => crate::cli::fail(e),
    }
    let project = args.archive.to_string_lossy();
    let channel = args.channel.unwrap_or(ReleaseType::Release).into();
    let version = find_pack_version(&project, args.version.as_deref(), channel)
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));
    Some(online::download(&version).await)
}

fn failed(error: InstanceError) -> ! {
    crate::cli::fail(format_args!("modpack installation failed: {error}"))
}

pub async fn handle(args: InstallArgs) {
    let instances = super::instances();
    let downloaded = from_modrinth(&instances, &args).await;
    let archive = downloaded.as_ref().map_or(&args.archive, |d| &d.archive);
    if args.check {
        let preview = instances.preview_mrpack(archive);
        drop(downloaded);
        let preview = preview.unwrap_or_else(|e| failed(e));
        return super::preview::print(&preview, args.name.as_deref(), args.json);
    }
    #[cfg(feature = "discord")]
    let discord = {
        let project = args.archive.to_str().filter(|_| downloaded.is_some());
        discord::Game::of_pack(&instances, archive, args.name.as_deref(), project)
    };
    let show_progress = std::io::stderr().is_terminal();
    let result = instances
        .import_mrpack(archive, args.name.as_deref(), |done, total| {
            #[cfg(feature = "discord")]
            if let Some(discord) = &discord {
                discord.progress(done, total);
            }
            if show_progress {
                eprint!("\rpack files: {done}/{total}");
                if done == total {
                    eprintln!();
                }
            }
        })
        .await;
    drop(downloaded);
    #[cfg(feature = "discord")]
    if let Some(discord) = discord {
        discord.close();
    }
    match result {
        Ok(done) => println!(
            "{}: created '{}' ({}) with {} pack files; start it with `rml run`",
            Status::Ok.as_colored_str(),
            sanitize(&done.instance.name),
            super::summary(&done.instance),
            done.files
        ),
        Err(e) => failed(e),
    }
}
