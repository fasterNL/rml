use std::io::IsTerminal;
use std::path::PathBuf;

use clap::Args;
use musutils::types::Status;

#[derive(Args, Debug)]
pub struct InstallArgs {
    #[arg(value_name = "ARCHIVE", help = "Path to a Modrinth .mrpack file")]
    pub archive: PathBuf,

    #[arg(long, help = "Instance name (default: the name of the pack)")]
    pub name: Option<String>,
}

pub async fn handle(args: InstallArgs) {
    let show_progress = std::io::stderr().is_terminal();
    let result = super::instances()
        .import_mrpack(&args.archive, args.name.as_deref(), |done, total| {
            if show_progress {
                eprint!("\rpack files: {done}/{total}");
                if done == total {
                    eprintln!();
                }
            }
        })
        .await;
    match result {
        Ok(done) => println!(
            "{}: created '{}' ({}) with {} pack files; start it with `rml play`",
            Status::Ok.as_colored_str(),
            done.instance.name,
            super::summary(&done.instance),
            done.files
        ),
        Err(e) => crate::cli::fail(format_args!("modpack installation failed: {e}")),
    }
}
