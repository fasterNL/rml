use std::io::{IsTerminal, Write};

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::ServerError;

#[derive(Args, Debug)]
pub struct DeleteArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(short, long, help = "Do not ask for confirmation")]
    pub yes: bool,
}

pub fn handle(args: DeleteArgs) {
    let servers = super::servers();
    let dir = servers.dir(&args.name).unwrap_or_else(|e| super::fail(e));
    // Not after the question
    if super::is_running(&servers, &args.name) {
        super::fail(ServerError::Refused(format!(
            "server '{}' is running: stop it first",
            args.name
        )));
    }
    if !args.yes && dir.join("rml-server.json").is_file() {
        if !std::io::stdin().is_terminal() {
            crate::cli::fail("not a terminal: pass --yes to delete");
        }
        eprint!("Delete {} with all its worlds? [y/N] ", dir.display());
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        if std::io::stdin().read_line(&mut answer).is_err()
            || !matches!(answer.trim(), "y" | "Y" | "yes")
        {
            crate::cli::fail("not deleted");
        }
    }
    // Also reports a missing server and a directory without rml-server.json
    servers
        .delete(&args.name)
        .unwrap_or_else(|e| super::fail(e));
    println!("{}: deleted '{}'", Status::Ok.as_colored_str(), args.name);
}
