use std::io::{IsTerminal, Write};

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;

#[derive(Args, Debug, Clone)]
pub struct RemoveArgs {
    #[arg(
        required = true,
        value_name = "NAME",
        help = "File names of the screenshots",
        add = ArgValueCompleter::new(crate::cli::completion::screenshot_names)
    )]
    pub names: Vec<String>,

    #[arg(short, long, help = "Do not ask for confirmation")]
    pub yes: bool,

    #[command(flatten)]
    pub target: super::Target,
}

pub fn handle(args: RemoveArgs) {
    let (screenshots, label) = super::open_target(&args.target);
    // A bad name fails before anything is asked
    for name in &args.names {
        screenshots
            .find(name)
            .unwrap_or_else(|e| crate::cli::fail(e));
    }
    if !args.yes {
        if !std::io::stdin().is_terminal() {
            crate::cli::fail("not a terminal: pass --yes to delete");
        }
        eprint!(
            "Delete {} from {label} for good? [y/N] ",
            args.names.join(", ")
        );
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        if std::io::stdin().read_line(&mut answer).is_err()
            || !matches!(answer.trim(), "y" | "Y" | "yes")
        {
            crate::cli::fail("not deleted");
        }
    }
    let removed = screenshots
        .remove(&args.names)
        .unwrap_or_else(|e| crate::cli::fail(e));
    for shot in removed {
        println!("{}: deleted '{}'", Status::Ok.as_colored_str(), shot.name);
    }
}
