use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;

use crate::cli::text::printable;

#[derive(Args, Debug)]
pub struct RenameArgs {
    #[arg(
        value_name = "OLD",
        help = "Instance to rename",
        add = ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub name: String,

    #[arg(value_name = "NEW", help = "Its new name")]
    pub new_name: String,
}

pub fn handle(args: RenameArgs) {
    let done = super::instances()
        .rename(&args.name, &args.new_name)
        .unwrap_or_else(|e| crate::cli::fail(e));
    if let Some(e) = done.shortcut_error {
        eprintln!(
            "{}: a shortcut still starts the old name: {}",
            Status::Warn.for_stderr(),
            printable(e)
        );
    }
    println!(
        "{}: renamed '{}' to '{}'",
        Status::Ok.as_colored_str(),
        args.name,
        done.instance.name
    );
}
