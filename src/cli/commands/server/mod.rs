pub mod adopt;
pub mod backup;
pub mod builds;
pub mod console;
pub mod create;
pub mod datapack;
pub mod delete;
pub mod edit;
#[cfg(feature = "modrinth")]
pub mod install;
mod launch;
pub mod list;
pub mod players;
pub mod relocate;
pub(crate) mod settings;
pub mod start;
pub mod stop;
pub mod world;

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::{
    Server, ServerContent, ServerCore, ServerError, ServerIcon, ServerState, ServerStatus, Servers,
};

#[allow(clippy::large_enum_variant)]
#[derive(Subcommand)]
pub enum ServerCommands {
    /// Create a server and install its files
    Create(create::CreateArgs),
    /// Make a server of a directory that has a jar of your own
    Adopt(adopt::AdoptArgs),
    #[cfg(feature = "modrinth")]
    /// Create a server from a Modrinth .mrpack file and install it
    Install(install::InstallArgs),
    /// List the builds of a core for a Minecraft version
    Builds(builds::BuildsArgs),
    /// List your servers and what they do
    List(list::ListArgs),
    /// Start a server in the background
    Start(start::StartArgs),
    /// Save the world and stop a server
    Stop(stop::StopArgs),
    /// Stop a server, if it runs, and start it again
    Restart(start::RestartArgs),
    /// Show the state, the address and the players of a server
    Status(list::StatusArgs),
    /// Run a command in the console of a server
    Send(console::SendArgs),
    /// Follow the console of a server and type commands
    Console(console::ConsoleArgs),
    /// Who is online, the whitelist, operators and bans
    Players(players::PlayersArgs),
    /// Back up the world, also of a running server
    Backup(backup::BackupArgs),
    /// List the backups of the world
    Backups(backup::BackupsArgs),
    /// Put a backup of the world back
    Restore(backup::RestoreArgs),
    /// The data packs of the world
    Datapack {
        #[command(subcommand)]
        command: datapack::DatapackCommands,
    },
    /// The world of a server
    World {
        #[command(subcommand)]
        command: world::WorldCommands,
    },
    /// Give a stopped server another name
    Rename(relocate::RelocateArgs),
    /// Copy a stopped server, with a port of its own
    Clone(relocate::RelocateArgs),
    /// Change the settings of a server
    Edit(edit::EditArgs),
    /// Delete a server with its worlds
    Delete(delete::DeleteArgs),
    /// The background process of a server; `start` runs it
    #[command(hide = true)]
    Host(NameArgs),
}

#[derive(Args, Debug)]
pub struct NameArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,
}

/// [`ServerCore`] as it is typed.
#[derive(ValueEnum, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Core {
    /// The server of Mojang, without mods or plugins
    #[default]
    Vanilla,
    /// Fabric mods
    Fabric,
    /// Quilt and most Fabric mods
    Quilt,
    /// NeoForge mods
    #[value(name = "neoforge")]
    NeoForge,
    /// Forge mods
    Forge,
    /// Bukkit and Spigot plugins, faster than vanilla
    Paper,
    /// Paper with more settings
    Purpur,
    /// Paper for many players; most plugins do not work
    Folia,
    /// A server jar of your own
    Custom,
}

impl From<Core> for ServerCore {
    fn from(core: Core) -> Self {
        match core {
            Core::Vanilla => ServerCore::Vanilla,
            Core::Fabric => ServerCore::Fabric,
            Core::Quilt => ServerCore::Quilt,
            Core::NeoForge => ServerCore::NeoForge,
            Core::Forge => ServerCore::Forge,
            Core::Paper => ServerCore::Paper,
            Core::Purpur => ServerCore::Purpur,
            Core::Folia => ServerCore::Folia,
            Core::Custom => ServerCore::Custom,
        }
    }
}

/// [`ServerContent`] as it is typed, or `auto`.
#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loads {
    /// Find it out from the jar and the directories
    Auto,
    /// Mods of a loader that is not known: files only, nothing from Modrinth
    Mods,
    /// Plugins for Bukkit and Spigot
    Plugins,
    /// Fabric mods
    Fabric,
    /// Quilt and most Fabric mods
    Quilt,
    /// NeoForge mods
    #[value(name = "neoforge")]
    NeoForge,
    /// Forge mods
    Forge,
    /// Paper plugins
    Paper,
    /// Folia plugins
    Folia,
    /// Purpur plugins
    Purpur,
}

impl Loads {
    /// What `set_content` takes.
    fn content(self) -> Option<ServerContent> {
        match self {
            Loads::Auto => None,
            Loads::Mods => Some(ServerContent::Mods),
            Loads::Plugins => Some(ServerContent::Plugins),
            Loads::Fabric => Some(ServerContent::Of(ServerCore::Fabric)),
            Loads::Quilt => Some(ServerContent::Of(ServerCore::Quilt)),
            Loads::NeoForge => Some(ServerContent::Of(ServerCore::NeoForge)),
            Loads::Forge => Some(ServerContent::Of(ServerCore::Forge)),
            Loads::Paper => Some(ServerContent::Of(ServerCore::Paper)),
            Loads::Folia => Some(ServerContent::Of(ServerCore::Folia)),
            Loads::Purpur => Some(ServerContent::Of(ServerCore::Purpur)),
        }
    }
}

/// How to say what the jar of a custom server loads.
pub(crate) fn loads_hint(name: &str, values: &str) -> String {
    format!("run `rml server edit {} --loads <{values}>`", word(name))
}

/// What a custom server loads, for `status`.
fn loads_text(name: &str, server: &Server) -> String {
    match server.content() {
        Ok(Some(ServerContent::Mods)) => "mods (loader not known)".into(),
        Ok(Some(ServerContent::Of(core))) => {
            format!("{} of {core}", ServerContent::Of(core).dir())
        }
        Ok(Some(content)) => content.to_string(),
        Ok(None) => format!(
            "nothing known; choose with `rml server edit {} --loads <mods|plugins|...>`",
            shown(&word(name))
        ),
        Err(e) => shown(&e.to_string()),
    }
}

/// `Paper build 133`
fn core_text(core: ServerCore, build: Option<&str>) -> String {
    match build {
        Some(build) => format!("{} build {}", core.title(), shown(build)),
        None => core.title().to_string(),
    }
}

/// The core of a server: `Paper build 133`, or `Custom (beta.jar)`.
fn server_core_text(
    servers: &Servers,
    name: &str,
    core: ServerCore,
    build: Option<&str>,
) -> String {
    match jar_of(servers, name, core) {
        Some(jar) => format!("{} ({})", core.title(), shown(&jar)),
        None => core_text(core, build),
    }
}

/// The jar of a custom server.
fn jar_of(servers: &Servers, name: &str, core: ServerCore) -> Option<String> {
    if core != ServerCore::Custom {
        return None;
    }
    servers.core(name).ok().and_then(|choice| choice.jar)
}

fn warn_if_folia(core: ServerCore) {
    if core == ServerCore::Folia {
        warn("most plugins do not support Folia: only those made for it work");
    }
}

pub async fn handle(command: ServerCommands) {
    match command {
        ServerCommands::Create(args) => create::handle(args).await,
        ServerCommands::Adopt(args) => adopt::handle(args).await,
        #[cfg(feature = "modrinth")]
        ServerCommands::Install(args) => install::handle(args).await,
        ServerCommands::Builds(args) => builds::handle(args).await,
        ServerCommands::List(args) => list::handle(args),
        ServerCommands::Start(args) => start::handle(args).await,
        ServerCommands::Stop(args) => stop::handle(args),
        ServerCommands::Restart(args) => start::restart(args).await,
        ServerCommands::Status(args) => list::status(args),
        ServerCommands::Send(args) => console::send(args),
        ServerCommands::Console(args) => console::handle(args),
        ServerCommands::Players(args) => players::handle(args),
        ServerCommands::Backup(args) => backup::handle(args),
        ServerCommands::Backups(args) => backup::list(args),
        ServerCommands::Restore(args) => backup::restore(args),
        ServerCommands::Datapack { command } => datapack::handle(command).await,
        ServerCommands::World { command } => world::handle(command).await,
        ServerCommands::Rename(args) => relocate::rename(args),
        ServerCommands::Clone(args) => relocate::copy(args),
        ServerCommands::Edit(args) => edit::handle(args).await,
        ServerCommands::Delete(args) => delete::handle(args),
        // It writes to the log of the server: nobody reads its output
        ServerCommands::Host(args) => {
            if let Err(e) = rmlib::extra::server::host(&servers(), &args.name).await {
                crate::cli::fail(e);
            }
        }
    }
}

fn servers() -> Servers {
    Servers::load().unwrap_or_else(|e| crate::cli::fail(e))
}

/// Ends with the error and what to do about it.
fn fail(error: ServerError) -> ! {
    // It can hold the output of an installer
    let text = error.to_string();
    let text = text.lines().map(shown).collect::<Vec<_>>().join("\n");
    let hint = match &error {
        ServerError::Orphaned {
            name,
            verified: true,
            ..
        } => format!("run `rml server stop {} --force`", word(name)),
        ServerError::EulaNotAccepted(name) => {
            format!("run `rml server start {} --accept-eula`", word(name))
        }
        ServerError::Downgrade { .. } => {
            "back up what you value and pass --allow-downgrade".to_string()
        }
        ServerError::NoAnswer(name) => {
            format!("run `rml server stop {} --force`", word(name))
        }
        ServerError::NoContent(name)
            if !servers()
                .core(name)
                .is_ok_and(|c| c.core == ServerCore::Custom) =>
        {
            format!("run `rml server edit {} --core <CORE>`", word(name))
        }
        ServerError::NoContent(name) => loads_hint(name, "mods|plugins|..."),
        _ => crate::cli::fail(text),
    };
    crate::cli::fail(format!("{text}\n{hint}"))
}

/// A name as it is typed in a shell.
fn word(name: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "-_.".contains(c);
    if name.chars().all(plain) {
        name.to_string()
    } else {
        format!("'{}'", name.replace('\'', r"'\''"))
    }
}

/// `localhost:25565`, as it is typed in the game.
fn place(status: &ServerStatus) -> String {
    let address = shown(&status.address);
    if address.contains(':') {
        format!("[{address}]:{}", status.port)
    } else {
        format!("{address}:{}", status.port)
    }
}

fn json(servers: &Servers, server: &Server, status: &ServerStatus) -> serde_json::Value {
    let mut json = serde_json::json!({
        "name": server.name,
        "path": server.dir,
        "config": server.config,
        "status": status,
    });
    if let Ok(Some(icon)) = servers.icon(&server.name) {
        json["config"]["icon"] = icon.into();
    }
    if let Some(jar) = jar_of(servers, &server.name, status.core) {
        json["jar"] = jar.into();
    }
    if status.core == ServerCore::Custom {
        let content = server.content().ok().flatten();
        json["loads"] = serde_json::json!(content.map(|c| c.as_str()));
    }
    json
}

/// Stores the choice and says why players do not see a chosen one.
fn set_icon(servers: &Servers, name: &str, icon: Option<&str>) -> Result<(), ServerError> {
    let done = servers.set_icon(name, icon)?;
    let Some(icon) = icon else { return Ok(()) };
    match done {
        ServerIcon::WrongSize => warn(format!(
            "the game takes only a 64x64 PNG: players do not see the icon '{}'",
            shown(icon)
        )),
        ServerIcon::KeptOwn => {
            warn("server-icon.png of the server is your own file: players keep seeing it")
        }
        _ => {}
    }
    Ok(())
}

/// Text of the server without what a terminal would act on.
fn shown(line: &str) -> String {
    crate::cli::text::sanitize(line)
}

/// Before the EULA is accepted for somebody: they have to say so.
fn ask_eula(accepted: bool) {
    use std::io::{IsTerminal, Write};
    if accepted {
        return;
    }
    let link = rmlib::extra::server::EULA_URL;
    if !std::io::stdin().is_terminal() {
        crate::cli::fail(format!(
            "a server needs the Minecraft EULA to be accepted: read {link} and pass --accept-eula"
        ));
    }
    eprint!("Do you accept the Minecraft EULA ({link})? [y/N] ");
    let _ = std::io::stderr().flush();
    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer).is_err()
        || !matches!(answer.trim(), "y" | "Y" | "yes")
    {
        crate::cli::fail("the EULA was not accepted");
    }
}

fn warn(text: impl std::fmt::Display) {
    eprintln!("{}: {text}", Status::Warn.for_stderr());
}

/// Said when a server lets in anybody from other computers under any name.
fn warn_if_open(server: &Server) {
    if server.properties().is_ok_and(|p| p.open_to_anyone()) {
        warn(
            "with online-mode off and an address other than localhost anyone who reaches the server can join under any name, also that of an operator",
        );
    }
}

/// A name or a command stays as written; a relative path would depend on where
/// the server is started from.
fn java_setting(java: PathBuf) -> PathBuf {
    super::instance::java_setting(java)
}

fn is_running(servers: &Servers, name: &str) -> bool {
    servers.status(name).is_ok_and(|s| s.state.is_active())
}

fn state_text(status: &ServerStatus) -> String {
    match (&status.state, &status.exit) {
        (ServerState::Crashed, Some(exit)) => format!("crashed ({})", shown(exit)),
        (state, _) => state.to_string(),
    }
}
