use std::io::{IsTerminal, Write};

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;

#[derive(Args, Debug, Clone)]
pub struct RemoveArgs {
    #[arg(
        value_name = "SERVER",
        help = "Name, address or number in the list",
        add = ArgValueCompleter::new(crate::cli::completion::server_selectors)
    )]
    pub server: String,

    #[arg(short, long, help = "Do not ask for confirmation")]
    pub yes: bool,

    #[command(flatten)]
    pub target: super::Target,
}

pub fn handle(args: RemoveArgs) {
    let (servers, label) = super::open_target(&args.target);
    // A bad selector fails before anything is asked
    let server = servers
        .find(&args.server)
        .unwrap_or_else(|e| crate::cli::fail(e));
    let what = format!(
        "'{}' ({})",
        super::shown(&server.name),
        super::shown(&server.address)
    );
    if !args.yes {
        if !std::io::stdin().is_terminal() {
            crate::cli::fail("not a terminal: pass --yes to remove");
        }
        eprint!("Remove {what} from {label}? [y/N] ");
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        if std::io::stdin().read_line(&mut answer).is_err()
            || !matches!(answer.trim(), "y" | "Y" | "yes")
        {
            crate::cli::fail("not removed");
        }
    }
    // Only the one that was asked about
    servers
        .remove_at(server.index, &server.name, &server.address)
        .unwrap_or_else(|e| crate::cli::fail(e));
    println!("{}: removed {what}", Status::Ok.as_colored_str());
}
