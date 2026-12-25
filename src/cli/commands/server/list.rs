use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use rmlib::extra::server::{Server, ServerCore, ServerError, ServerState, ServerStatus, Servers};

#[derive(Args, Debug)]
pub struct ListArgs {
    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct StatusArgs {
    #[arg(help = "Name of the server (default: all of them)",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: Option<String>,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

fn look(servers: &Servers, name: &str) -> Result<(Server, ServerStatus), ServerError> {
    Ok((servers.get(name)?, servers.status(name)?))
}

pub fn handle(args: ListArgs) {
    all(args.json, |_, name, _, status| {
        let core = match status.core {
            ServerCore::Vanilla => String::new(),
            core => format!(" ({})", super::core_text(core, status.build.as_deref())),
        };
        let mut line = format!(
            "{name}\tMinecraft {}{core}\t{}\t{}",
            status.version,
            super::place(status),
            status.state
        );
        if !status.players.is_empty() {
            line += &format!("\t{} online", status.players.len());
        }
        println!("{line}");
    });
}

fn all(json: bool, print: impl Fn(&Servers, &str, &Server, &ServerStatus)) {
    let servers = super::servers();
    let names = servers.names().unwrap_or_else(|e| super::fail(e));
    let found = names.iter().map(|name| (name, look(&servers, name)));
    if json {
        let out: Vec<_> = found
            .map(|(name, found)| match found {
                Ok((server, status)) => super::json(&servers, &server, &status),
                Err(e) => serde_json::json!({"name": name, "error": e.to_string()}),
            })
            .collect();
        println!("{}", serde_json::Value::from(out));
        return;
    }
    if names.is_empty() {
        eprintln!("no servers in {}", servers.root().display());
    }
    for (name, found) in found {
        match found {
            Ok((server, status)) => print(&servers, name, &server, &status),
            Err(e) => println!("{name}\tbroken: {e}"),
        }
    }
}

pub fn status(args: StatusArgs) {
    let Some(name) = args.name else {
        return all(args.json, |servers, _, server, status| {
            describe(servers, server, status)
        });
    };
    let servers = super::servers();
    let (server, status) = look(&servers, &name).unwrap_or_else(|e| super::fail(e));
    if args.json {
        println!("{}", super::json(&servers, &server, &status));
    } else {
        describe(&servers, &server, &status);
    }
}

fn describe(servers: &Servers, server: &Server, status: &ServerStatus) {
    println!("{}: {}", server.name, super::state_text(status));
    println!("  Minecraft {}", status.version);
    if status.core != ServerCore::Vanilla {
        let core = super::core_text(status.core, status.build.as_deref());
        println!("  core: {core}");
    }
    println!("  address: {}", super::place(status));
    if let Ok(Some(icon)) = servers.icon(&server.name) {
        println!("  icon: {}", super::shown(&icon));
    }
    if let Some(pid) = status.pid {
        println!("  process: {pid}");
    }
    if let Some(started) = status.started {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(started, |now| now.as_secs());
        let seconds = now.saturating_sub(started);
        println!(
            "  up for: {}",
            crate::cli::commands::instance::playtime::duration(seconds)
        );
    }
    if status.restarts > 0 {
        println!("  started again after a crash: {} times", status.restarts);
    }
    if status.state == ServerState::Running {
        let names: Vec<String> = status.players.iter().map(|p| super::shown(p)).collect();
        println!("  players: {} {}", names.len(), names.join(", "));
    }
    if status.state == ServerState::Orphaned {
        println!(
            "  its background process is gone; end it with `rml server stop {} --force`",
            super::word(&server.name)
        );
    }
}
