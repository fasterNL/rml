use std::path::PathBuf;

use clap::{Args, ValueHint};
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::instances::ExportOptions;

use crate::cli::text::printable;

#[derive(Args, Debug)]
pub struct ExportArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(
        short,
        long,
        value_name = "FILE.mrpack",
        value_hint = ValueHint::FilePath,
        help = "Where to write the pack (default: <NAME>.mrpack, which must not exist)"
    )]
    pub output: Option<PathBuf>,

    #[arg(long = "version", value_name = "V", help = "Version of the pack")]
    pub pack_version: Option<String>,

    #[arg(
        long,
        value_name = "PATH",
        num_args = 1..,
        value_hint = ValueHint::AnyPath,
        help = "More files or directories of the instance to put in the pack"
    )]
    pub include: Vec<PathBuf>,
}

pub async fn handle(args: ExportArgs) {
    let output = args.output.unwrap_or_else(|| {
        let output = PathBuf::from(format!("{}.mrpack", args.name));
        if output.symlink_metadata().is_ok() {
            crate::cli::fail(format_args!(
                "{} already exists: choose the file with -o",
                output.display()
            ));
        }
        output
    });
    let mut options = ExportOptions::default();
    options.version = args.pack_version;
    options.include = args.include;
    match super::instances()
        .export_mrpack(&args.name, &output, &options)
        .await
    {
        Ok(report) => {
            for path in &report.skipped {
                eprintln!(
                    "{}: not in the pack (a link or special file): {}",
                    Status::Warn.for_stderr(),
                    printable(path.display())
                );
            }
            println!(
                "{}: exported '{}' to {} ({} files from Modrinth, {} stored)",
                Status::Ok.as_colored_str(),
                args.name,
                report.path.display(),
                report.linked,
                report.overrides
            );
        }
        Err(e) => crate::cli::fail(format_args!("export failed: {e}")),
    }
}
