use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::{
    PendingRestart, Properties, Server, ServerChange, ServerCore, ServerError, Servers,
    VersionChange,
};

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

    #[arg(
        long,
        value_enum,
        value_name = "CORE",
        help = "Another core: the world is backed up, the server has to be stopped"
    )]
    pub core: Option<super::Core>,

    #[arg(
        long,
        value_name = "BUILD",
        help = "Another build of the core (with another core or version: default the newest stable one)"
    )]
    pub core_version: Option<String>,

    #[arg(
        long,
        conflicts_with_all = ["version_id", "core", "core_version", "jar"],
        help = "Move to the newest stable build of the core"
    )]
    pub update_core: bool,

    #[arg(
        long,
        value_name = "FILENAME",
        help = "Another jar in the server directory, for a custom server (with --core custom to become one)"
    )]
    pub jar: Option<String>,

    #[arg(
        long,
        value_enum,
        value_name = "VALUE",
        help = "What the jar of a custom server loads, for its mods or plugins"
    )]
    pub loads: Option<super::Loads>,

    #[arg(
        long,
        value_name = "HOURS|off",
        value_parser = parse_every,
        help = "Back up the world of the running server every so many hours, 1 to 720; off ends it"
    )]
    pub backup_every: Option<Every>,

    #[arg(
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u32).range(1..),
        help = "How many of these scheduled backups to keep (default 5)"
    )]
    pub backup_every_keep: Option<u32>,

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

/// `--backup-every`: hours, or `None` for off.
#[derive(Clone, Copy, Debug)]
pub struct Every(Option<u32>);

fn parse_every(text: &str) -> Result<Every, String> {
    match text {
        "off" => Ok(Every(None)),
        text => match text.parse() {
            Ok(hours @ 1..=720) => Ok(Every(Some(hours))),
            _ => Err("expected hours from 1 to 720, or off".into()),
        },
    }
}

/// What `--unset` takes besides the properties.
const SETTINGS: [&str; 8] = [
    "icon",
    "ram",
    "java",
    "jvm-args",
    "auto-restart",
    "backup-before-start",
    "backup-every",
    "backup-every-keep",
];

pub async fn handle(mut args: EditArgs) {
    let icon = args.settings.icon.take();
    if let Some(icon) = &icon {
        crate::icons::check(icon);
    }
    let servers = super::servers();
    let mut server = servers.get(&args.name).unwrap_or_else(|e| super::fail(e));
    let mut properties = server.properties().unwrap_or_else(|e| super::fail(e));
    let moves = args.version_id.is_some()
        || args.core.is_some()
        || args.core_version.is_some()
        || args.update_core
        || args.jar.is_some();
    if moves && super::is_running(&servers, &server.name) {
        super::fail(ServerError::AlreadyRunning(server.name));
    }
    // Before anything is changed
    if args.loads.is_some() {
        let to = args.core.map(ServerCore::from).unwrap_or_else(|| {
            let present = servers.core(&server.name);
            present.unwrap_or_else(|e| super::fail(e)).core
        });
        if to != ServerCore::Custom {
            crate::cli::fail(format!(
                "--loads is for a custom server: '{}' loads what its core does",
                server.name
            ));
        }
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
    let EditArgs {
        settings, unset, ..
    } = &args;
    let store = |server: &mut Server, properties: &mut Properties| {
        for key in unset {
            match key.as_str() {
                // Stored apart, below
                "icon" => {}
                "ram" => server.config.ram = None,
                "java" => server.config.java = None,
                "jvm-args" => server.config.jvm_args = None,
                "auto-restart" => server.config.auto_restart = false,
                "backup-before-start" => server.config.backup_before_start = None,
                "backup-every" => server.config.backup_every_hours = None,
                "backup-every-keep" => server.config.backup_every_keep = None,
                key => {
                    properties.remove(key);
                }
            }
        }
        // Modes are written as the new version reads them
        if let Some(Every(hours)) = args.backup_every {
            server.config.backup_every_hours = hours;
        }
        if args.backup_every_keep.is_some() {
            server.config.backup_every_keep = args.backup_every_keep;
        }
        let current = server.config.version_id.clone();
        if let Some(version) = &args.version_id {
            server.config.version_id.clone_from(version);
        }
        settings.clone().store(&mut server.config, properties);
        server.config.version_id = current;
    };
    for key in unset {
        if !SETTINGS.contains(&key.as_str()) && properties.get(key).is_none() {
            super::warn(format!("{key} is not set in server.properties"));
        }
    }
    let old_java = server.config.java.clone();
    store(&mut server, &mut properties);
    // Checked before anything is written
    properties.port().unwrap_or_else(|e| super::fail(e));
    server.config.check().unwrap_or_else(|e| super::fail(e));
    // First, as the settings stay as they are when it fails
    if moves {
        let present = servers
            .core(&server.name)
            .unwrap_or_else(|e| super::fail(e));
        if args.update_core && present.core == ServerCore::Vanilla {
            crate::cli::fail(format!(
                "server '{}' is vanilla: there is no core to update",
                server.name
            ));
        }
        let to = args.core.map(ServerCore::from).unwrap_or(present.core);
        if args.jar.is_some() && to != ServerCore::Custom {
            crate::cli::fail("--jar is for a custom server: add --core custom");
        }
        if to == ServerCore::Custom && args.jar.is_none() && present.jar.is_none() {
            crate::cli::fail("--core custom needs --jar with a jar in the server directory");
        }
        if args.update_core && present.core == ServerCore::Custom {
            crate::cli::fail(format!(
                "server '{}' runs your own jar, which has no builds: replace it, or choose another with --jar",
                server.name
            ));
        }
        let mut change = ServerChange::default();
        change.jar = (args.jar.clone()).filter(|jar| present.jar.as_ref() != Some(jar));
        change.version = (args.version_id.clone()).filter(|v| *v != server.config.version_id);
        change.core = (args.core.map(ServerCore::from)).filter(|c| *c != present.core);
        change.build = args.core_version.clone();
        change.allow_downgrade = args.allow_downgrade;
        change.java = (server.config.java != old_java).then(|| server.config.java.clone());
        // The present choice again changes nothing
        let other_build = change.build.is_some() && change.build != present.build;
        if args.update_core
            || change.version.is_some()
            || change.core.is_some()
            || change.jar.is_some()
            || other_build
        {
            let done = servers
                .change(&server.name, &change, super::launch::progress())
                .await
                .unwrap_or_else(|e| super::fail(e));
            report(&servers, &server.name, &done);
            // It may have taken minutes: what was saved meanwhile stays
            server = servers.get(&args.name).unwrap_or_else(|e| super::fail(e));
            properties = server.properties().unwrap_or_else(|e| super::fail(e));
            store(&mut server, &mut properties);
        } else if args.version_id.is_some() {
            println!(
                "{}: '{}' is now Minecraft {}",
                Status::Ok.as_colored_str(),
                server.name,
                server.config.version_id
            );
        }
    }
    servers
        .save(&server)
        .and_then(|()| server.save_properties(&properties))
        .unwrap_or_else(|e| super::fail(e));
    if let Some(loads) = args.loads {
        servers
            .set_content(&server.name, loads.content())
            .unwrap_or_else(|e| super::fail(e));
    }
    if let Some(icon) = icon {
        super::set_icon(&servers, &server.name, icon.as_deref()).unwrap_or_else(|e| super::fail(e));
    }
    println!("{}: saved '{}'", Status::Ok.as_colored_str(), server.name);
    super::warn_if_open(&server);
    let scheduled = args.backup_every.is_some() || args.backup_every_keep.is_some();
    if scheduled
        && server.config.backup_every_hours.is_some()
        && servers
            .core(&server.name)
            .is_ok_and(|c| c.core == ServerCore::Folia)
    {
        super::warn("Folia cannot be backed up while it runs: the scheduled backups are skipped");
    }
    // What the jar loads and the schedule of backups are nothing a running server
    // has to take up with a restart
    let waits = (args.loads.is_none()
        && !scheduled
        && !args.unset.iter().any(|k| k.starts_with("backup-every")))
        || !matches!(
            servers.pending_restart(&server.name),
            Ok(PendingRestart::Changes { properties, settings })
                if properties.is_empty() && settings.is_empty()
        );
    if waits && super::is_running(&servers, &server.name) {
        eprintln!(
            "{}: it runs with the old settings until `rml server restart {}`",
            Status::Inf.for_stderr(),
            super::word(&server.name)
        );
    }
}

fn report(servers: &Servers, name: &str, done: &VersionChange) {
    if let Some(backup) = &done.backup {
        let of = if done.from == done.to {
            "as it was".to_string()
        } else {
            format!("of Minecraft {}", super::shown(&done.from))
        };
        println!(
            "{}: the world {of} is backup {}",
            Status::Inf.as_colored_str(),
            backup.id
        );
    }
    let mut with = match done.to_core {
        ServerCore::Vanilla if done.from_core == ServerCore::Vanilla => String::new(),
        ServerCore::Vanilla => ", vanilla".to_string(),
        core => {
            let build = done.to_build.as_deref();
            format!(", {}", super::server_core_text(servers, name, core, build))
        }
    };
    if !done.stable {
        with += " (not a stable build)";
    }
    println!(
        "{}: '{name}' is now Minecraft {}{with}",
        Status::Ok.as_colored_str(),
        super::shown(&done.to)
    );
    for warning in &done.warnings {
        super::warn(super::shown(&warning.to_string()));
    }
    if done.from_core != done.to_core {
        super::warn_if_folia(done.to_core);
    }
}
