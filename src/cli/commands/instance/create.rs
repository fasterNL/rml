use std::path::PathBuf;

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::profiles::InstanceConfig;

#[derive(Args, Debug)]
pub struct CreateArgs {
    #[arg(help = "Name of the new instance")]
    pub name: String,

    #[arg(
        long = "version",
        value_name = "VERSION",
        help = "Minecraft version ID",
        add = ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub version_id: String,

    #[cfg(feature = "fabric")]
    #[cfg_attr(feature = "quilt", arg(conflicts_with = "quilt"))]
    #[cfg_attr(feature = "neoforge", arg(conflicts_with = "neoforge"))]
    #[cfg_attr(feature = "forge", arg(conflicts_with = "forge"))]
    #[arg(
        long,
        value_name = "LOADER",
        num_args = 0..=1,
        default_missing_value = "latest",
        help = "Use Fabric; without a value the latest loader",
        add = ArgValueCompleter::new(crate::cli::completion::installed_fabric_versions)
    )]
    pub fabric: Option<String>,

    #[cfg(feature = "quilt")]
    #[cfg_attr(feature = "neoforge", arg(conflicts_with = "neoforge"))]
    #[cfg_attr(feature = "forge", arg(conflicts_with = "forge"))]
    #[arg(
        long,
        value_name = "LOADER",
        num_args = 0..=1,
        default_missing_value = "latest",
        help = "Use Quilt; without a value the latest loader",
        add = ArgValueCompleter::new(crate::cli::completion::installed_quilt_versions)
    )]
    pub quilt: Option<String>,

    #[cfg(feature = "neoforge")]
    #[cfg_attr(feature = "forge", arg(conflicts_with = "forge"))]
    #[arg(
        long,
        value_name = "VERSION",
        num_args = 0..=1,
        default_missing_value = "latest",
        help = "Use NeoForge; without a value the latest release",
        add = ArgValueCompleter::new(crate::cli::completion::installed_neoforge_versions)
    )]
    pub neoforge: Option<String>,

    #[cfg(feature = "forge")]
    #[arg(
        long,
        value_name = "VERSION",
        num_args = 0..=1,
        default_missing_value = "latest",
        help = "Use Forge; without a value the latest release",
        add = ArgValueCompleter::new(crate::cli::completion::installed_forge_versions)
    )]
    pub forge: Option<String>,

    #[arg(short, long, help = "Memory for the JVM (e.g., 4G)",
        add = ArgValueCompleter::new(crate::cli::completion::memory_sizes)
    )]
    pub ram: Option<String>,

    #[arg(
        long,
        value_name = "RUNTIME_OR_PATH",
        help = "Java runtime name, executable path, or command on PATH",
        add = ArgValueCompleter::new(crate::cli::completion::java_runtimes)
    )]
    pub java: Option<PathBuf>,

    #[arg(
        short,
        long,
        value_name = "NAME",
        conflicts_with = "username",
        help = "Play with this saved account profile",
        add = ArgValueCompleter::new(crate::cli::completion::profile_names)
    )]
    pub profile: Option<String>,

    #[arg(short, long, help = "Offline player nickname",
        add = ArgValueCompleter::new(crate::cli::completion::nicknames)
    )]
    pub username: Option<String>,

    #[cfg(feature = "ely")]
    #[arg(short, long, help = "Use Ely.by (and its profile with --profile)")]
    pub ely: bool,

    #[arg(long, allow_hyphen_values = true, help = "Additional JVM arguments",
        add = ArgValueCompleter::new(crate::cli::completion::jvm_args)
    )]
    pub jvm_args: Option<String>,

    #[arg(long, allow_hyphen_values = true, help = "Additional game arguments",
        add = ArgValueCompleter::new(crate::cli::completion::game_args)
    )]
    pub game_args: Option<String>,

    #[cfg(feature = "resman-worlds")]
    #[arg(
        long,
        value_name = "KEEP",
        num_args = 0..=1,
        default_missing_value = "5",
        value_parser = clap::value_parser!(u32).range(1..),
        help = "Back up changed worlds before every launch, keeping KEEP (5) of them"
    )]
    pub backup_worlds: Option<u32>,

    #[arg(
        long,
        value_name = "COMMAND",
        allow_hyphen_values = true,
        help = "Command to start Java with, e.g. \"gamemoderun mangohud\"",
        add = ArgValueCompleter::new(crate::cli::completion::wrappers)
    )]
    pub wrapper: Option<String>,

    #[arg(
        long,
        value_name = "KEY=VALUE",
        value_parser = crate::cli::commands::launch_args::parse_env,
        help = "Set a variable for the game; may be repeated",
        add = ArgValueCompleter::new(crate::cli::completion::variables)
    )]
    pub env: Vec<(String, String)>,

    #[command(flatten)]
    pub stored: super::stored::StoredArgs,
}

pub fn handle(mut args: CreateArgs) {
    let icon = args.stored.icon.take();
    if let Some(icon) = &icon {
        crate::icons::check(icon);
    }
    #[cfg(feature = "fabric")]
    let fabric = args.fabric;
    #[cfg(not(feature = "fabric"))]
    let fabric = None;
    #[cfg(feature = "quilt")]
    let quilt = args.quilt;
    #[cfg(not(feature = "quilt"))]
    let quilt = None;
    #[cfg(feature = "neoforge")]
    let neoforge = args.neoforge;
    #[cfg(not(feature = "neoforge"))]
    let neoforge = None;
    #[cfg(feature = "forge")]
    let forge = args.forge;
    #[cfg(not(feature = "forge"))]
    let forge = None;
    #[cfg(feature = "ely")]
    let ely = args.ely.then_some(true);
    #[cfg(not(feature = "ely"))]
    let ely = None;

    let mut config = InstanceConfig {
        version_id: Some(args.version_id),
        fabric,
        quilt,
        neoforge,
        forge,
        ram: args.ram,
        java: args.java.map(super::java_setting),
        profile: args.profile.is_some().then_some(true),
        username: args.profile.or(args.username),
        ely,
        jvm_args: args.jvm_args,
        game_args: args.game_args,
        ..Default::default()
    };
    let instances = super::instances();
    let mut settings = rmlib::extra::instances::LaunchSettings {
        wrapper: args.wrapper.filter(|w| !w.trim().is_empty()),
        env: args.env.into_iter().collect(),
        ..Default::default()
    };
    args.stored.store(&mut config, &mut settings);
    // Checked before anything is created
    settings
        .apply(&mut Default::default())
        .unwrap_or_else(|e| crate::cli::fail(e));
    let created = instances.create(&args.name, &config).and_then(|instance| {
        if settings != Default::default() {
            instances.set_launch_settings(&instance.name, &settings)?;
        }
        #[cfg(feature = "resman-worlds")]
        if let Some(keep) = args.backup_worlds {
            instances.set_world_backup_keep(&instance.name, Some(keep))?;
        }
        if let Some(icon) = &icon {
            super::set_icon(&instances, &instance.name, Some(icon))?;
        }
        Ok(instance)
    });
    match created {
        Ok(instance) => println!(
            "{}: created '{}' ({}) in {}",
            Status::Ok.as_colored_str(),
            instance.name,
            super::summary(&instance),
            instance.dir.display()
        ),
        Err(e) => crate::cli::fail(e),
    }
}
