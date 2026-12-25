use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::{Properties, ServerConfig, ServerError};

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
    super::ask_eula(args.accept_eula);

    let server = servers
        .create(&args.name, &config, &properties)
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
    println!(
        "{}: created '{}' (Minecraft {}) in {}; start it with `rml server start {}`",
        Status::Ok.as_colored_str(),
        server.name,
        server.config.version_id,
        server.dir.display(),
        super::word(&server.name),
    );
    super::warn_if_open(&server);
}
