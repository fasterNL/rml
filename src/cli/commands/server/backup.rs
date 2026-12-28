use std::io::{IsTerminal, Write};

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::resman::worlds::BackupInfo;
use rmlib::extra::server::{SAVE_TIMEOUT, ServerError};

#[derive(Args, Debug)]
pub struct BackupArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u32).range(1..),
        help = "Keep only the N newest backups"
    )]
    pub keep: Option<u32>,
}

#[derive(Args, Debug)]
pub struct BackupsArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct RestoreArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(
        help = "Backup id (default: the newest one not made by a restore)",
        add = ArgValueCompleter::new(crate::cli::completion::server_backups)
    )]
    pub backup: Option<String>,

    #[arg(short, long, help = "Replace the world without asking")]
    pub yes: bool,
}

pub fn handle(args: BackupArgs) {
    let made = super::servers()
        .backup(&args.name, args.keep, SAVE_TIMEOUT)
        .unwrap_or_else(|e| super::fail(e));
    for path in &made.backup.skipped {
        super::warn(format!(
            "not in the backup (a link or special file): {}",
            super::shown(&path.display().to_string())
        ));
    }
    println!(
        "{}: backed up the world of '{}' as {} to {}",
        Status::Ok.as_colored_str(),
        args.name,
        made.backup.id,
        made.backup.path.display()
    );
    if made.removed > 0 {
        println!(
            "{}: removed {} old backups",
            Status::Inf.as_colored_str(),
            made.removed
        );
    }
    if made.saving_was_off {
        super::warn(
            "saving of the world was turned off before and still is: `save-on` turns it on",
        );
    }
}

fn size(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / 1_048_576.0)
}

pub fn list(args: BackupsArgs) {
    let backups = super::servers()
        .backups(&args.name)
        .unwrap_or_else(|e| super::fail(e));
    if args.json {
        let seconds = |backup: &BackupInfo| {
            let since = backup.created.duration_since(std::time::UNIX_EPOCH);
            since.map_or(0, |time| time.as_secs())
        };
        let out: Vec<_> = backups
            .iter()
            .map(|backup| {
                serde_json::json!({
                    "id": backup.id,
                    "world": backup.world,
                    "path": backup.path,
                    "size": backup.size,
                    "created": seconds(backup),
                    "reason": backup.reason.as_str(),
                })
            })
            .collect();
        println!("{}", serde_json::Value::from(out));
        return;
    }
    if backups.is_empty() {
        eprintln!("no backups of '{}'", args.name);
    }
    for backup in backups {
        println!(
            "{}\t{}\t{}",
            super::shown(&backup.id),
            size(backup.size),
            backup.reason.as_str()
        );
    }
}

pub fn restore(args: RestoreArgs) {
    let servers = super::servers();
    let server = servers.get(&args.name).unwrap_or_else(|e| super::fail(e));
    // Not after the question
    if super::is_running(&servers, &args.name) {
        super::fail(ServerError::Refused(format!(
            "server '{}' is running: stop it first",
            args.name
        )));
    }
    let world = server.world_name().unwrap_or_else(|e| super::fail(e));
    let backup = server
        .worlds()
        .find_backup(&world, args.backup.as_deref())
        .unwrap_or_else(|e| crate::cli::fail(e));
    if !args.yes && server.dir.join(&world).is_dir() {
        if !std::io::stdin().is_terminal() {
            crate::cli::fail("not a terminal: pass --yes to replace the world");
        }
        eprint!(
            "Replace the world of '{}' with backup {}? It is backed up first. [y/N] ",
            args.name,
            super::shown(&backup.id)
        );
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        if std::io::stdin().read_line(&mut answer).is_err()
            || !matches!(answer.trim(), "y" | "Y" | "yes")
        {
            crate::cli::fail("not restored");
        }
    }
    // The id that was shown, even if another backup appears meanwhile
    let restored = servers
        .restore(&args.name, Some(&backup.id))
        .unwrap_or_else(|e| super::fail(e));
    if let Some(old) = &restored.replaced {
        println!(
            "{}: the replaced world is backup {}",
            Status::Inf.as_colored_str(),
            old.id
        );
    }
    println!(
        "{}: restored the world of '{}' from backup {}",
        Status::Ok.as_colored_str(),
        args.name,
        super::shown(&restored.from.id)
    );
}
