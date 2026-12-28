use std::path::PathBuf;

use clap::{Args, ValueHint};
use musutils::types::Status;

use crate::cli::text::{printable, sanitize};

#[derive(Args, Debug)]
pub struct ImportArgs {
    #[arg(
        value_name = "PATH",
        value_hint = ValueHint::AnyPath,
        help = "Instance directory or exported zip of Prism Launcher or MultiMC"
    )]
    pub source: PathBuf,

    #[arg(long, help = "Instance name (default: the name in the source)")]
    pub name: Option<String>,

    #[arg(long, help = "Only show what would be made")]
    pub check: bool,

    #[arg(short, long, requires = "check", help = "With --check: print JSON")]
    pub json: bool,
}

pub fn handle(args: ImportArgs) {
    if args.check {
        let preview = super::instances()
            .preview_prism(&args.source)
            .unwrap_or_else(|e| crate::cli::fail(format_args!("import failed: {e}")));
        return super::preview::print(&preview, args.name.as_deref(), args.json);
    }
    match super::instances().import_prism(&args.source, args.name.as_deref()) {
        Ok(done) => {
            for skipped in &done.skipped {
                eprintln!(
                    "{}: not imported: {}",
                    Status::Warn.for_stderr(),
                    printable(skipped)
                );
            }
            if let Some(args) = &done.instance.config.jvm_args {
                eprintln!(
                    "{}: JVM arguments: {}",
                    Status::Inf.for_stderr(),
                    sanitize(args)
                );
            }
            println!(
                "{}: created '{}' ({}) with {} files; start it with `rml run`",
                Status::Ok.as_colored_str(),
                sanitize(&done.instance.name),
                super::summary(&done.instance),
                done.files
            );
        }
        Err(e) => crate::cli::fail(format_args!("import failed: {e}")),
    }
}
