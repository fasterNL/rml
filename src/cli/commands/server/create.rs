use std::path::PathBuf;

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::{
    CoreChoice, Properties, Server, ServerConfig, ServerCore, ServerError, Servers, guess_version,
};

#[derive(Args, Debug)]
pub struct CreateArgs {
    #[arg(help = "Name of the new server")]
    pub name: String,

    #[arg(
        long = "version",
        value_name = "VERSION",
        required_unless_present_any = ["jar", "from_instance"],
        help = "Minecraft version ID, 1.2.5 or newer; older ones need --jar (default with --jar: guessed from it)",
        add = ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub version_id: Option<String>,

    #[arg(
        long,
        value_name = "INSTANCE",
        requires = "world",
        conflicts_with_all = ["version_id", "core", "core_version", "jar", "loads", "seed"],
        help = "Play a world of this instance with others: its version, loader, mods and a copy of the world",
        add = ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub from_instance: Option<String>,

    #[arg(
        long,
        value_name = "WORLD",
        requires = "from_instance",
        help = "With --from-instance: the world that is copied",
        add = ArgValueCompleter::new(crate::cli::completion::from_instance_worlds)
    )]
    pub world: Option<String>,

    #[arg(
        long,
        value_enum,
        value_name = "CORE",
        help = "What runs the server: vanilla (the default), a core for mods or plugins, or custom with --jar"
    )]
    pub core: Option<super::Core>,

    #[arg(
        long,
        value_name = "BUILD",
        conflicts_with = "jar",
        help = "A build of the core (default: the newest stable one)"
    )]
    pub core_version: Option<String>,

    #[arg(
        long,
        value_name = "FILE",
        help = "A server jar of your own, which is copied into the server",
        add = ArgValueCompleter::new(crate::cli::completion::jar_files)
    )]
    pub jar: Option<PathBuf>,

    #[arg(
        long,
        value_enum,
        value_name = "VALUE",
        help = "With --jar: what it loads, for its mods or plugins (default: found out)"
    )]
    pub loads: Option<super::Loads>,

    #[arg(
        long,
        help = "Accept the Minecraft EULA (https://aka.ms/MinecraftEULA) without being asked"
    )]
    pub accept_eula: bool,

    #[command(flatten)]
    pub settings: super::settings::SettingsArgs,

    #[arg(
        long,
        value_name = "SEED",
        allow_hyphen_values = true,
        help = "Seed of the world"
    )]
    pub seed: Option<String>,
}

pub async fn handle(mut args: CreateArgs) {
    let icon = args.settings.icon.take();
    if let Some(icon) = &icon {
        crate::icons::check(icon);
    }
    let servers = super::servers();
    if args.from_instance.is_some() {
        return from_instance(&servers, args, icon).await;
    }
    let core: ServerCore = match (args.core, &args.jar) {
        (None | Some(super::Core::Custom), Some(_)) => ServerCore::Custom,
        (Some(_), Some(_)) => crate::cli::fail("--jar is a core of its own: leave out --core"),
        (Some(super::Core::Custom), None) => {
            crate::cli::fail("--core custom needs --jar with your server jar")
        }
        (core, None) => core.unwrap_or_default().into(),
    };
    // Not a rule of clap: with one, a form could not tell that --version is missing too
    if args.core_version.is_some() && args.core.is_none() {
        use clap::{CommandFactory, error::ErrorKind};
        let text = "--core-version needs a --core";
        crate::cli::Cli::command()
            .error(ErrorKind::MissingRequiredArgument, text)
            .exit();
    }
    if args.core_version.is_some() && matches!(core, ServerCore::Vanilla | ServerCore::Custom) {
        crate::cli::fail("--core-version needs a --core other than vanilla and custom");
    }
    if args.loads.is_some() && core != ServerCore::Custom {
        crate::cli::fail("--loads is for a server with a jar of your own: add --jar");
    }
    let jar = args.jar.as_deref().map(musutils::fs::expand);
    if let Some(jar) = &jar
        && !jar.is_file()
    {
        crate::cli::fail(format!("no such file: {}", jar.display()));
    }
    let version = args
        .version_id
        .or_else(|| jar.as_deref().and_then(guess_version))
        .unwrap_or_else(|| {
            crate::cli::fail("the jar does not tell its Minecraft version: pass --version")
        });
    let mut config = ServerConfig::new(version);
    let mut properties = Properties::new_server();
    if let Some(seed) = &args.seed {
        properties.set("level-seed", seed);
    }
    args.settings.store(&mut config, &mut properties);
    // Not after the question
    if servers.get(&args.name).is_ok() {
        super::fail(ServerError::AlreadyExists(args.name));
    }
    super::ask_eula(args.accept_eula);

    let server = match &jar {
        Some(jar) => servers.create_custom(&args.name, &config, &properties, jar),
        None => {
            let choice = CoreChoice::new(core, args.core_version.as_deref());
            servers.create_with_core(&args.name, &config, &properties, &choice)
        }
    }
    .unwrap_or_else(|e| super::fail(e));
    let chosen = match args.loads {
        Some(loads) => servers.set_content(&server.name, loads.content()),
        None => Ok(()),
    };
    let installed = match chosen.and_then(|()| server.accept_eula()) {
        Ok(()) => super::launch::install(&servers, &server.name).await,
        failed => failed,
    };
    let installed = installed.and_then(|()| match &icon {
        Some(icon) => super::set_icon(&servers, &server.name, Some(icon)),
        None => Ok(()),
    });
    if let Err(e) = installed {
        // It was never started: there is nothing in it to lose
        let _ = servers.delete(&server.name);
        super::fail(e);
    }
    let installed = servers.installed_core(&server.name).ok().flatten();
    let build = installed.and_then(|i| i.build);
    let with = match core {
        ServerCore::Vanilla => String::new(),
        core => {
            let build = build.as_ref().map(|b| b.id.as_str());
            let text = super::server_core_text(&servers, &server.name, core, build);
            format!(", {text}")
        }
    };
    println!(
        "{}: created '{}' (Minecraft {}{with}) in {}; start it with `rml server start {}`",
        Status::Ok.as_colored_str(),
        server.name,
        server.config.version_id,
        server.dir.display(),
        super::word(&server.name),
    );
    super::warn_if_folia(core);
    super::warn_if_open(&server);
}

async fn from_instance(servers: &Servers, args: CreateArgs, icon: Option<String>) {
    // Both, as clap requires each with the other
    let (Some(instance), Some(world)) = (&args.from_instance, &args.world) else {
        crate::cli::fail("--from-instance needs --world");
    };
    let instance = crate::cli::commands::instance::instances()
        .get(instance)
        .unwrap_or_else(|e| crate::cli::fail(e));
    // Not after the question
    if servers.get(&args.name).is_ok() {
        super::fail(ServerError::AlreadyExists(args.name));
    }
    super::ask_eula(args.accept_eula);
    let made = servers
        .create_from_instance(&instance, world, &args.name, super::launch::progress())
        .await
        .unwrap_or_else(|e| super::fail(e));
    let name = made.server.name.clone();
    let settings = || -> Result<Server, ServerError> {
        let mut server = servers.get(&name)?;
        let mut properties = server.properties()?;
        args.settings
            .clone()
            .store(&mut server.config, &mut properties);
        properties.port()?;
        server.config.check()?;
        servers.save(&server)?;
        server.save_properties(&properties)?;
        server.accept_eula()?;
        Ok(server)
    };
    let installed = match settings() {
        Ok(_) => super::launch::install(servers, &name).await,
        Err(failed) => Err(failed),
    };
    let installed = installed.and_then(|()| match &icon {
        Some(icon) => super::set_icon(servers, &name, Some(icon)),
        None => Ok(()),
    });
    if let Err(e) = installed {
        // It was never started, and the instance keeps its world
        let _ = servers.delete(&name);
        super::fail(e);
    }
    let server = servers.get(&name).unwrap_or_else(|e| super::fail(e));
    let listed = |files: &[String]| {
        let files: Vec<String> = files.iter().map(|f| super::shown(f)).collect();
        files.join(", ")
    };
    if !made.client_only.is_empty() {
        println!(
            "{}: left out, as they are for clients only: {}",
            Status::Inf.as_colored_str(),
            listed(&made.client_only)
        );
    }
    if !made.unchecked.is_empty() {
        super::warn(format!(
            "copied without knowing whether they run on a server: {}",
            listed(&made.unchecked)
        ));
    }
    let port = server.properties().and_then(|p| p.port());
    println!(
        "{}: created '{name}' (Minecraft {}) with the world '{}' on port {}; start it with `rml server start {}`",
        Status::Ok.as_colored_str(),
        super::shown(&server.config.version_id),
        super::shown(world),
        port.unwrap_or_else(|e| super::fail(e)),
        super::word(&name),
    );
    super::warn_if_open(&server);
}
