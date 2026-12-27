use std::path::Path;

use clap::{Args, Subcommand};
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::Server;

#[derive(Subcommand, Debug)]
pub enum DatapackCommands {
    /// List the data packs of a server's world
    List(ListArgs),
    /// Add a data pack to the world
    Add(AddArgs),
    /// Delete a data pack
    Remove(PackArgs),
    /// Enable a disabled data pack
    Enable(PackArgs),
    /// Disable a data pack, keeping the file
    Disable(PackArgs),
}

#[derive(Args, Debug)]
pub struct ListArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct AddArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(help = "A .zip file, or the Modrinth slug or ID of a data pack")]
    pub pack: String,

    #[arg(long, help = "Make a running server load it at once with `reload`")]
    pub reload: bool,
}

#[derive(Args, Debug)]
pub struct PackArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(
        help = "Name of the data pack",
        add = ArgValueCompleter::new(crate::cli::completion::server_datapacks)
    )]
    pub pack: String,

    #[arg(long, help = "Make a running server notice at once with `reload`")]
    pub reload: bool,
}

pub async fn handle(command: DatapackCommands) {
    match command {
        DatapackCommands::List(args) => list(args),
        DatapackCommands::Add(args) => {
            let server = server(&args.name);
            server.check_datapacks().unwrap_or_else(|e| super::fail(e));
            let added = add(&server, &args.pack).await;
            println!("{}: added {added}", Status::Ok.as_colored_str());
            applied(&args.name, args.reload);
        }
        DatapackCommands::Remove(args) => {
            change(args, "removed", |server, pack| server.remove_datapack(pack))
        }
        DatapackCommands::Enable(args) => change(args, "enabled", |server, pack| {
            server.set_datapack(pack, true)
        }),
        DatapackCommands::Disable(args) => change(args, "disabled", |server, pack| {
            server.set_datapack(pack, false)
        }),
    }
}

fn server(name: &str) -> Server {
    super::servers()
        .get(name)
        .unwrap_or_else(|e| super::fail(e))
}

fn change(
    args: PackArgs,
    done: &str,
    work: impl FnOnce(&Server, &str) -> Result<(), rmlib::extra::server::ServerError>,
) {
    work(&server(&args.name), &args.pack).unwrap_or_else(|e| super::fail(e));
    println!(
        "{}: {done} {}",
        Status::Ok.as_colored_str(),
        super::shown(&args.pack)
    );
    applied(&args.name, args.reload);
}

/// The names of the added files.
async fn add(server: &Server, pack: &str) -> String {
    let local = pack.ends_with(".zip") || pack.contains(std::path::is_separator);
    if local {
        let added = server
            .add_datapack(Path::new(&musutils::fs::expand(pack)))
            .unwrap_or_else(|e| super::fail(e));
        return super::shown(&added.name);
    }
    download(server, pack).await
}

#[cfg(feature = "modrinth")]
async fn download(server: &Server, pack: &str) -> String {
    use rmlib::extra::modrinth::{InstallParams, install};

    let world = server.world().unwrap_or_else(|e| super::fail(e));
    let params = InstallParams {
        minecraft_version: Some(server.config.version_id.clone()),
        ..InstallParams::default()
    };
    let result = install::install_datapack_into(pack, &world, &params)
        .await
        .unwrap_or_else(|e| crate::cli::fail(format_args!("install failed: {e}")));
    for skipped in &result.skipped {
        super::warn(format!(
            "it also needs {}, which is not installed",
            super::shown(&skipped.project_id)
        ));
    }
    let names: Vec<String> = result
        .installed
        .iter()
        .map(|file| super::shown(&file.filename))
        .collect();
    names.join(", ")
}

#[cfg(not(feature = "modrinth"))]
async fn download(_server: &Server, pack: &str) -> String {
    crate::cli::fail(format!(
        "{pack} is not a .zip file, and this build cannot download from Modrinth"
    ))
}

/// A running server has to be told.
fn applied(name: &str, reload: bool) {
    let servers = super::servers();
    if !super::is_running(&servers, name) {
        return;
    }
    if reload {
        servers
            .connect(name)
            .and_then(|client| client.send("reload"))
            .unwrap_or_else(|e| super::fail(e));
        eprintln!("{}: sent `reload`", Status::Inf.for_stderr());
    } else {
        eprintln!(
            "{}: '{name}' runs: `rml server send {} reload` applies it; a pack that changes world generation needs a restart",
            Status::Inf.for_stderr(),
            super::word(name)
        );
    }
}

fn list(args: ListArgs) {
    let server = server(&args.name);
    server.check_datapacks().unwrap_or_else(|e| super::fail(e));
    let packs = server.datapacks().unwrap_or_else(|e| super::fail(e));
    if args.json {
        let out: Vec<_> = packs
            .iter()
            .map(|pack| {
                serde_json::json!({
                    "name": pack.name,
                    "path": pack.path,
                    "enabled": pack.enabled,
                })
            })
            .collect();
        println!("{}", serde_json::Value::from(out));
        return;
    }
    if packs.is_empty() {
        eprintln!("no data packs in '{}'", args.name);
    }
    for pack in packs {
        let off = if pack.enabled { "" } else { "\tdisabled" };
        println!("{}{off}", super::shown(&pack.name));
    }
}
