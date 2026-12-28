use crate::shared::reach::reach;
use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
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
    all(args.json, true, listed, |servers, name, _, status| {
        let core = match status.core {
            ServerCore::Vanilla => String::new(),
            core => {
                let build = status.build.as_deref();
                format!(" ({})", super::server_core_text(servers, name, core, build))
            }
        };
        let mut line = format!(
            "{}\tMinecraft {}{core}\t{}\t{}",
            super::shown(name),
            super::shown(&status.version),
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
    with_found: bool,
    value: impl Fn(&Servers, &str, &Server, &ServerStatus) -> serde_json::Value,
    print: impl Fn(&Servers, &str, &Server, &ServerStatus),
) {
    let servers = super::servers();
    let names = servers.names().unwrap_or_else(|e| super::fail(e));
    // Directories that could be adopted: a problem with them does not hide the servers
    let unset = if with_found {
        servers.found().unwrap_or_else(|e| {
            super::warn(super::shown(&e.to_string()));
            Vec::new()
        })
    } else {
        Vec::new()
    };
    let found = names.iter().map(|name| (name, look(&servers, name)));
    if json {
        let mut out: Vec<_> = found
            .map(|(name, found)| match found {
                Ok((server, status)) => value(&servers, name, &server, &status),
                Err(e) => serde_json::json!({"name": name, "error": e.to_string()}),
            })
            .collect();
        out.extend(unset.iter().map(|dir| {
            serde_json::json!({
                "name": dir.name,
                "found": true,
                "jars": dir.jars,
                "version": dir.version,
            })
        }));
        println!("{}", serde_json::Value::from(out));
        return;
    }
    if names.is_empty() && unset.is_empty() {
        eprintln!("no servers in {}", servers.root().display());
    }
    for (name, found) in found {
        match found {
            Ok((server, status)) => print(&servers, name, &server, &status),
            Err(e) => println!(
                "{}\tbroken: {}",
                super::shown(name),
                super::shown(&e.to_string())
            ),
        }
    }
    for dir in unset {
        let version = dir.version.as_deref().unwrap_or("unknown version");
        println!(
            "{}\tnot set up\t{}\t",
            super::shown(&dir.name),
            super::shown(version)
        );
        eprintln!(
            "{}: set it up with `rml server adopt {}`",
            Status::Inf.for_stderr(),
            super::shown(&super::word(&dir.name))
        );
    }
}

pub fn status(args: StatusArgs) {
    // Once for all servers, and only when asked for
    let public = args.public_ip.then(public_address);
    let public = public.as_ref();
    let value = |servers: &Servers, server: &Server, status: &ServerStatus| {
        let mut json = super::json(servers, server, status);
        json["lan_addresses"] = serde_json::json!(server.lan_addresses().unwrap_or_default());
        let networks = reach(server).unwrap_or_default().into_iter().map(|one| {
            serde_json::json!({
                "address": one.address, "adapter": one.adapter, "vpn": one.vpn,
            })
        });
        json["networks"] = networks.collect();
        json["pending_restart"] = match servers.pending_restart(&server.name) {
            Ok(PendingRestart::Changes {
                properties,
                settings,
            }) => serde_json::json!({"properties": properties, "settings": settings}),
            Ok(PendingRestart::Unknown) => "unknown".into(),
            Ok(_) => serde_json::Value::Null,
            Err(e) => serde_json::json!({"error": e.to_string()}),
        };
        if let Some(ip) = public {
            json["public_address"] = SocketAddr::new(*ip, status.port).to_string().into();
        }
        json
    };
    let Some(name) = args.name else {
        // Without the directories that are no servers yet
        return all(
            args.json,
            false,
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
    println!(
        "{}: {}",
        super::shown(&server.name),
        super::state_text(status)
    );
    println!("  Minecraft {}", super::shown(&status.version));
    if status.core != ServerCore::Vanilla {
        let build = status.build.as_deref();
        let core = super::server_core_text(servers, &server.name, status.core, build);
        println!("  core: {core}");
    }
    if status.core == ServerCore::Custom {
        println!("  loads: {}", super::loads_text(&server.name, server));
    }
    println!("  address: {}", super::place(status));
    for reach in reach(server).unwrap_or_default() {
        println!("  for others: {} ({})", reach.address, reach.network());
    }
    if let Some(ip) = public {
        println!(
            "  public address: {} (from api.ipify.org; the router has to forward the port)",
            SocketAddr::new(*ip, status.port)
        );
    }
    if let Some(hours) = server.config.backup_every_hours {
        let keep = match server.config.backup_every_keep {
            Some(keep) => format!(", keeping {keep}"),
            None => ", keeping 5".into(),
        };
        println!("  backups: every {hours} h while it runs{keep}");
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
            super::shown(&super::word(&server.name))
        );
    }
}
