use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use rmlib::extra::server::{
    PendingRestart, Server, ServerCore, ServerError, ServerState, ServerStatus, Servers, public_ip,
};
use std::net::{IpAddr, SocketAddr};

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

    #[arg(
        long,
        help = "Also ask api.ipify.org for the public IP, which thereby learns it"
    )]
    pub public_ip: bool,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

fn look(servers: &Servers, name: &str) -> Result<(Server, ServerStatus), ServerError> {
    Ok((servers.get(name)?, servers.status(name)?))
}

pub fn handle(args: ListArgs) {
    let listed = |servers: &Servers, _: &str, server: &Server, status: &ServerStatus| {
        super::json(servers, server, status)
    };
    all(args.json, listed, |_, name, _, status| {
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

fn all(
    json: bool,
    value: impl Fn(&Servers, &str, &Server, &ServerStatus) -> serde_json::Value,
    print: impl Fn(&Servers, &str, &Server, &ServerStatus),
) {
    let servers = super::servers();
    let names = servers.names().unwrap_or_else(|e| super::fail(e));
    let found = names.iter().map(|name| (name, look(&servers, name)));
    if json {
        let out: Vec<_> = found
            .map(|(name, found)| match found {
                Ok((server, status)) => value(&servers, name, &server, &status),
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
    // Once for all servers, and only when asked for
    let public = args.public_ip.then(public_address);
    let public = public.as_ref();
    let value = |servers: &Servers, server: &Server, status: &ServerStatus| {
        let mut json = super::json(servers, server, status);
        json["lan_addresses"] = serde_json::json!(server.lan_addresses().unwrap_or_default());
        json["pending_restart"] = match servers.pending_restart(&server.name) {
            Ok(PendingRestart::Changes {
                properties,
                settings,
            }) => serde_json::json!({"properties": properties, "settings": settings}),
            Ok(PendingRestart::Unknown) => "unknown".into(),
            _ => serde_json::Value::Null,
        };
        if let Some(ip) = public {
            json["public_address"] = SocketAddr::new(*ip, status.port).to_string().into();
        }
        json
    };
    let Some(name) = args.name else {
        return all(
            args.json,
            |servers, _, server, status| value(servers, server, status),
            |servers, _, server, status| describe(servers, server, status, public),
        );
    };
    let servers = super::servers();
    let (server, status) = look(&servers, &name).unwrap_or_else(|e| super::fail(e));
    if args.json {
        println!("{}", value(&servers, &server, &status));
    } else {
        describe(&servers, &server, &status, public);
    }
}

fn public_address() -> IpAddr {
    // The request blocks, so it may not run on a thread of the runtime
    match std::thread::spawn(public_ip).join() {
        Ok(found) => found.unwrap_or_else(|e| super::fail(e)),
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

fn describe(servers: &Servers, server: &Server, status: &ServerStatus, public: Option<&IpAddr>) {
    println!("{}: {}", server.name, super::state_text(status));
    println!("  Minecraft {}", status.version);
    if status.core != ServerCore::Vanilla {
        let core = super::core_text(status.core, status.build.as_deref());
        println!("  core: {core}");
    }
    println!("  address: {}", super::place(status));
    let lan = server.lan_addresses().unwrap_or_default();
    if !lan.is_empty() {
        let lan: Vec<String> = lan.iter().map(SocketAddr::to_string).collect();
        println!("  on the local network: {}", lan.join(", "));
    }
    if let Some(ip) = public {
        println!(
            "  public address: {} (from api.ipify.org; the router has to forward the port)",
            SocketAddr::new(*ip, status.port)
        );
    }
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
    if let Ok(PendingRestart::Changes {
        properties,
        settings,
    }) = servers.pending_restart(&server.name)
    {
        let changed: Vec<String> = settings
            .iter()
            .chain(&properties)
            .map(|key| super::shown(key))
            .collect();
        if !changed.is_empty() {
            println!("  waits for a restart: {}", changed.join(", "));
        }
    }
    if status.state == ServerState::Orphaned {
        println!(
            "  its background process is gone; end it with `rml server stop {} --force`",
            super::word(&server.name)
        );
    }
}
