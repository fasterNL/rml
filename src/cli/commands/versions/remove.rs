//! `rml versions remove`.

use std::io::{IsTerminal, Write};
use std::path::PathBuf;

use clap::Args;
use musutils::types::Status;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct RemoveArgs {
    #[arg(
        help = "Installed version to remove, with its mod loaders",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub version_id: String,

    #[arg(
        short,
        long,
        value_name = "PATH",
        help = "Path to the Minecraft versions directory"
    )]
    pub directory: Option<PathBuf>,

    #[arg(short, long, help = "Do not ask for confirmation")]
    pub yes: bool,

    #[arg(short = 'j', long, help = "Print results as JSON")]
    pub json: bool,
}

/// The instances set to this version; it is only said, never a reason to stop.
fn users(id: &str) -> Vec<String> {
    #[cfg(feature = "instances")]
    {
        use rmlib::extra::instances::Instances;
        match Instances::load().and_then(|instances| instances.version_users(id)) {
            Ok(users) => return users.iter().map(|name| sanitize(name)).collect(),
            Err(e) => eprintln!(
                "{}: cannot tell which instances use it: {}",
                Status::Warn.for_stderr(),
                sanitize(&e.to_string())
            ),
        }
    }
    let _ = id;
    Vec::new()
}

pub fn handle(args: RemoveArgs) {
    let versions = super::directory(args.directory);
    let id = args.version_id;
    let shown = sanitize(&id);
    // Not to ask about something that is not there
    if !versions.join(&id).join(format!("{id}.json")).is_file() {
        crate::cli::fail(format!("{shown} is not installed"));
    }
    let users = users(&id);
    let used = (!users.is_empty())
        .then(|| format!("used by {}: playing installs it again", users.join(", ")));
    if !args.yes {
        if !std::io::stdin().is_terminal() {
            crate::cli::fail("not a terminal: pass --yes to remove");
        }
        if let Some(used) = &used {
            eprintln!("{}: {used}", Status::Warn.for_stderr());
        }
        eprint!("Remove Minecraft {shown} and its mod loaders? [y/N] ");
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        if std::io::stdin().read_line(&mut answer).is_err()
            || !matches!(answer.trim(), "y" | "Y" | "yes")
        {
            crate::cli::fail("not removed");
        }
    } else if let Some(used) = &used {
        eprintln!("{}: {used}", Status::Warn.for_stderr());
    }
    rmlib::core::version::remove_version(&versions, &id).unwrap_or_else(|e| crate::cli::fail(e));
    if args.json {
        println!("{}", serde_json::json!({"removed": id, "used_by": users}));
    } else {
        println!(
            "{}: removed {shown}; `rml clean` frees its libraries",
            Status::Ok.as_colored_str()
        );
    }
}
