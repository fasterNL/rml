use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::instances::worlds::BackupOptions;

#[derive(Args, Debug)]
pub struct BackupArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub instance: String,

    #[arg(
        help = "World folder in saves (default: every world)",
        add = ArgValueCompleter::new(crate::cli::completion::world_names)
    )]
    pub world: Option<String>,

    #[arg(
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u32).range(1..),
        help = "Keep only the N newest backups of each world backed up"
    )]
    pub keep: Option<u32>,

    #[arg(long, help = "Back up a world that a running game has open")]
    pub force: bool,
}

pub fn handle(args: BackupArgs) {
    let (_, worlds) = super::open(&args.instance);
    let names = match args.world {
        Some(world) => vec![world],
        None => worlds.names().unwrap_or_else(|e| crate::cli::fail(e)),
    };
    if names.is_empty() {
        eprintln!("no worlds in '{}'", args.instance);
    }
    let mut options = BackupOptions::default();
    options.force = args.force;
    let mut failed = false;
    for name in names {
        match worlds.backup(&name, &options) {
            Ok(backup) => {
                for path in &backup.skipped {
                    eprintln!(
                        "{}: not in the backup (a link or special file): {}",
                        Status::Warn.for_stderr(),
                        path.display()
                    );
                }
                println!(
                    "{}: backed up '{name}' as {} ({}) to {}",
                    Status::Ok.as_colored_str(),
                    backup.id,
                    super::size(backup.size),
                    backup.path.display()
                );
                if let Some(keep) = args.keep {
                    match worlds.rotate(&name, keep, None) {
                        Ok(removed) if removed.is_empty() => {}
                        Ok(removed) => println!(
                            "{}: removed {} old backups of '{name}'",
                            Status::Inf.as_colored_str(),
                            removed.len()
                        ),
                        Err(e) => {
                            failed = true;
                            eprintln!("error: {e}");
                        }
                    }
                }
            }
            Err(e) => {
                failed = true;
                eprintln!("error: {e}");
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
