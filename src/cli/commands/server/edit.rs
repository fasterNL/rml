use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::ServerError;

#[derive(Args, Debug)]
pub struct EditArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(
        long = "version",
        value_name = "VERSION",
        help = "Another Minecraft version: the world is backed up, the server has to be stopped",
        add = ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub version_id: Option<String>,

    #[arg(
        long,
        requires = "version_id",
        help = "Allow an older version, which may damage the world"
    )]
    pub allow_downgrade: bool,

    #[command(flatten)]
    pub settings: super::settings::SettingsArgs,

    #[arg(
        long,
        value_name = "KEY",
        help = "Put back the default of a property, or of ram, java, jvm-args, auto-restart, backup-before-start or icon; may be repeated",
        add = ArgValueCompleter::new(crate::cli::completion::server_property_names)
    )]
    pub unset: Vec<String>,

    #[arg(
        long,
        value_name = "KEY",
        help = "Set this property to a line read from the standard input, for a password"
    )]
    pub set_stdin: Option<String>,
}

pub async fn handle(mut args: EditArgs) {
    let icon = args.settings.icon.take();
    if let Some(icon) = &icon {
        crate::icons::check(icon);
    }
    let servers = super::servers();
    let mut server = servers.get(&args.name).unwrap_or_else(|e| super::fail(e));
    let mut properties = server.properties().unwrap_or_else(|e| super::fail(e));
    if args.version_id.is_some() && super::is_running(&servers, &server.name) {
        super::fail(ServerError::AlreadyRunning(server.name));
    }
    if let Some(key) = args.set_stdin.take() {
        let mut line = String::new();
        std::io::stdin()
            .read_line(&mut line)
            .unwrap_or_else(|e| crate::cli::fail(e));
        let value = line.trim_end_matches(['\r', '\n']).to_string();
        args.settings.set.push((key, value));
    }
    // The new icon, or none
    let icon = (icon.map(Some)).or(args.unset.iter().any(|k| k == "icon").then_some(None));
    for key in &args.unset {
        match key.as_str() {
            // Stored apart, below
            "icon" => {}
            "ram" => server.config.ram = None,
            "java" => server.config.java = None,
            "jvm-args" => server.config.jvm_args = None,
            "auto-restart" => server.config.auto_restart = false,
            "backup-before-start" => server.config.backup_before_start = None,
            key => {
                if !properties.remove(key) {
                    super::warn(format!("{key} is not set in server.properties"));
                }
            }
        }
    }
    // Modes are written as the new version reads them
    let current = server.config.version_id.clone();
    if let Some(version) = &args.version_id {
        server.config.version_id.clone_from(version);
    }
    args.settings.store(&mut server.config, &mut properties);
    server.config.version_id = current;
    // Checked before anything is written
    properties.port().unwrap_or_else(|e| super::fail(e));
    server.config.check().unwrap_or_else(|e| super::fail(e));
    // First, as the settings stay as they are when it fails
    if let Some(version) = &args.version_id {
        let done = servers
            .change_version(
                &server.name,
                version,
                args.allow_downgrade,
                super::launch::progress(),
            )
            .await
            .unwrap_or_else(|e| super::fail(e));
        if let Some(backup) = done.backup {
            println!(
                "{}: the world of Minecraft {} is backup {}",
                Status::Inf.as_colored_str(),
                done.from,
                backup.id
            );
        }
        println!(
            "{}: '{}' is now Minecraft {}",
            Status::Ok.as_colored_str(),
            server.name,
            done.to
        );
        server.config.version_id = done.to;
    }
    servers
        .save(&server)
        .and_then(|()| server.save_properties(&properties))
        .unwrap_or_else(|e| super::fail(e));
    if let Some(icon) = icon {
        super::set_icon(&servers, &server.name, icon.as_deref()).unwrap_or_else(|e| super::fail(e));
    }
    println!("{}: saved '{}'", Status::Ok.as_colored_str(), server.name);
    super::warn_if_open(&server);
    if super::is_running(&servers, &server.name) {
        eprintln!(
            "{}: it runs with the old settings until `rml server restart {}`",
            Status::Inf.for_stderr(),
            super::word(&server.name)
        );
    }
}
