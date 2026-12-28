use std::io::{IsTerminal, Write};

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::core::cancellation::CancellationToken;
use rmlib::extra::resman::worlds::RestoreOptions;

use crate::cli::text::sanitize;

#[derive(Args, Debug, Clone)]
pub struct RestoreArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::world_names))]
    pub world: String,

    #[arg(
        help = "Backup id (default: the newest one not made by a restore)",
        add = ArgValueCompleter::new(crate::cli::completion::backup_ids)
    )]
    pub backup: Option<String>,

    #[arg(
        long = "as",
        value_name = "NAME",
        help = "Restore as a world of this name"
    )]
    pub as_name: Option<String>,

    #[arg(short, long, help = "Replace an existing world without asking")]
    pub yes: bool,

    #[arg(long, help = "Also when a running game has the world open")]
    pub force: bool,

    #[command(flatten)]
    pub target: super::Target,
}

pub fn handle(args: RestoreArgs) {
    let super::Opened {
        worlds, game_dir, ..
    } = super::open(&args.target);
    // Fails on a bad world name before anything is asked
    let backup = worlds
        .find_backup(&args.world, args.backup.as_deref())
        .unwrap_or_else(|e| crate::cli::fail(e));
    // The id is the name of a file
    let id = sanitize(&backup.id);
    let target = args.as_name.as_deref().unwrap_or(&args.world);
    let dir = game_dir.join("saves").join(target);
    let mut options = RestoreOptions::default();
    options.force = args.force;
    options.replace = args.yes;
    // The id that was shown, even if another backup appears meanwhile
    options.backup = Some(backup.id.clone());
    options.as_name = args.as_name.clone();
    if !args.yes && dir.is_dir() {
        if !std::io::stdin().is_terminal() {
            crate::cli::fail(format!(
                "world '{target}' exists: pass --yes to replace it, or --as <NAME>"
            ));
        }
        eprint!("Replace world '{target}' with backup {id}? It is backed up first. [y/N] ");
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        if std::io::stdin().read_line(&mut answer).is_err()
            || !matches!(answer.trim(), "y" | "Y" | "yes")
        {
            crate::cli::fail("not restored");
        }
        options.replace = true;
    }
    let percent = super::Percent::of(format_args!("restoring world '{target}'"));
    let restored =
        worlds.restore_with_cancel(&args.world, &options, &CancellationToken::new(), |p| {
            percent.show(p)
        });
    drop(percent);
    let restored = restored.unwrap_or_else(|e| crate::cli::fail(e));
    if let Some(old) = &restored.replaced {
        println!(
            "{}: the replaced world is backup {}",
            Status::Inf.as_colored_str(),
            old.id
        );
    }
    println!(
        "{}: restored '{}' from backup {id}",
        Status::Ok.as_colored_str(),
        restored.world
    );
}
