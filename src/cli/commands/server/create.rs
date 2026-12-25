use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::{CoreChoice, Properties, ServerConfig, ServerCore, ServerError};

#[derive(Args, Debug)]
pub struct CreateArgs {
    #[arg(help = "Name of the new server")]
    pub name: String,

    #[arg(
        long = "version",
        value_name = "VERSION",
        help = "Minecraft version ID, 1.2.5 or newer",
        add = ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub version_id: String,

    #[arg(
        long,
        value_enum,
        value_name = "CORE",
        default_value_t,
        help = "What runs the server: vanilla, or a core for mods or plugins"
    )]
    pub core: super::Core,

    #[arg(
        long,
        value_name = "BUILD",
        requires = "core",
        help = "A build of the core (default: the newest stable one)"
    )]
    pub core_version: Option<String>,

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
    let mut config = ServerConfig::new(args.version_id);
    let mut properties = Properties::new_server();
    if let Some(seed) = &args.seed {
        properties.set("level-seed", seed);
    }
    args.settings.store(&mut config, &mut properties);
    // Not after the question
    if servers.get(&args.name).is_ok() {
        super::fail(ServerError::AlreadyExists(args.name));
    }
    let core = CoreChoice::new(args.core.into(), args.core_version.as_deref());
    if core.core == ServerCore::Vanilla && core.build.is_some() {
        crate::cli::fail("--core-version needs a --core other than vanilla");
    }
    super::ask_eula(args.accept_eula);

    let server = servers
        .create_with_core(&args.name, &config, &properties, &core)
        .unwrap_or_else(|e| super::fail(e));
    let installed = match server.accept_eula() {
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
    let with = match core.core {
        ServerCore::Vanilla => String::new(),
        core => format!(
            ", {}",
            super::core_text(core, build.as_ref().map(|b| b.id.as_str()))
        ),
    };
    println!(
        "{}: created '{}' (Minecraft {}{with}) in {}; start it with `rml server start {}`",
        Status::Ok.as_colored_str(),
        server.name,
        server.config.version_id,
        server.dir.display(),
        super::word(&server.name),
    );
    super::warn_if_folia(core.core);
    super::warn_if_open(&server);
}
