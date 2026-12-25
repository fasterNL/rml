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

    #[arg(long, help = "Only show what would be made")]
    pub check: bool,

    #[arg(short, long, requires = "check", help = "With --check: print JSON")]
    pub json: bool,
}

pub async fn handle(args: InstallArgs) {
    if args.check {
        let preview = super::instances()
            .preview_mrpack(&args.archive)
            .unwrap_or_else(|e| crate::cli::fail(format_args!("modpack installation failed: {e}")));
        return super::preview::print(&preview, args.name.as_deref(), args.json);
    }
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
            "{}: created '{}' ({}) with {} pack files; start it with `rml run`",
            Status::Ok.as_colored_str(),
            done.instance.name,
            super::summary(&done.instance),
            done.files
        ),
        Err(e) => crate::cli::fail(format_args!("modpack installation failed: {e}")),
    }
}
