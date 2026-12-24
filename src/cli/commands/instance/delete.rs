use std::io::{IsTerminal, Write};

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;

#[derive(Args, Debug)]
pub struct DeleteArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(short, long, help = "Do not ask for confirmation")]
    pub yes: bool,
}

pub fn handle(args: DeleteArgs) {
    let instances = super::instances();
    let dir = instances
        .dir(&args.name)
        .unwrap_or_else(|e| crate::cli::fail(e));
    if !args.yes && dir.join("rml.json").is_file() {
        if !std::io::stdin().is_terminal() {
            crate::cli::fail("not a terminal: pass --yes to delete");
        }
        eprint!(
            "Delete {} with all its worlds and mods? [y/N] ",
            dir.display()
        );
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        if std::io::stdin().read_line(&mut answer).is_err()
            || !matches!(answer.trim(), "y" | "Y" | "yes")
        {
            crate::cli::fail("not deleted");
        }
    }
    // Also reports a missing instance and a directory without rml.json
    if let Err(e) = instances.delete(&args.name) {
        crate::cli::fail(e);
    }
    println!("{}: deleted '{}'", Status::Ok.as_colored_str(), args.name);
}
