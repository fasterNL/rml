use std::path::PathBuf;

use clap::{Args, ValueEnum};
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Field {
    Ram,
    Java,
    Profile,
    Username,
    Ely,
    JvmArgs,
    GameArgs,
    Loader,
    BackupWorlds,
    Wrapper,
    Env,
    Window,
    Betafix,
    SpawnPath,
    Versions,
    Assets,
    Libs,
    AuthPath,
    Icon,
}

#[derive(Args, Debug)]
pub struct EditArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(
        long = "version",
        value_name = "VERSION",
        help = "Minecraft version ID",
        add = ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub version_id: Option<String>,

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
    #[arg(short, long, help = "Use Ely.by; turn off with --unset ely")]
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

    #[arg(
        long,
        value_name = "FIELD",
        value_delimiter = ',',
        help = "Remove settings, back to the default"
    )]
    pub unset: Vec<Field>,
}

pub fn handle(mut args: EditArgs) {
    let icon = args.stored.icon.take();
    if let Some(icon) = &icon {
        crate::icons::check(icon);
    }
    let instances = super::instances();
    let mut instance = instances
        .get(&args.name)
        .unwrap_or_else(|e| crate::cli::fail(e));
    let before = instance.config.clone();
    let kept = instances
        .world_backup_keep(&args.name)
        // A value that cannot be read can still be replaced or removed
        .unwrap_or(Some(0));
    let mut keep = kept;
    // Broken stored settings can still be replaced or removed
    let stored = instances.launch_settings(&args.name);
    let readable = stored.is_ok();
    let stored = stored.unwrap_or_default();
    let mut settings = stored.clone();
    let chosen = instances.icon(&args.name);
    // An icon given again is stored again: a shortcut may still have the old one
    let unset_icon = args.unset.iter().any(|f| matches!(f, Field::Icon));
    let icon = (icon.map(Some))
        .or(unset_icon.then_some(None))
        .filter(|new| new.is_some() || !chosen.is_ok_and(|old| old.is_none()));
    let config = &mut instance.config;

    for field in &args.unset {
        match field {
            Field::Ram => config.ram = None,
            Field::Java => config.java = None,
            Field::Profile => config.profile = None,
            Field::Username => (config.username, config.profile) = (None, None),
            Field::Ely => config.ely = None,
            Field::JvmArgs => config.jvm_args = None,
            Field::GameArgs => config.game_args = None,
            Field::Loader => config.clear_loader(),
            Field::BackupWorlds => keep = None,
            Field::Wrapper => settings.wrapper = None,
            Field::Env => settings.env.clear(),
            Field::Window => settings.window = None,
            Field::Betafix => config.betafix = None,
            Field::SpawnPath => config.spawn_path = None,
            Field::Versions => config.versions = None,
            Field::Assets => config.assets = None,
            Field::Libs => config.libs = None,
            Field::AuthPath => config.auth_path = None,
            // Stored apart, below
            Field::Icon => {}
        }
    }

    #[cfg(feature = "fabric")]
    let fabric = args.fabric;
    #[cfg(not(feature = "fabric"))]
    let fabric: Option<String> = None;
    #[cfg(feature = "quilt")]
    let quilt = args.quilt;
    #[cfg(not(feature = "quilt"))]
    let quilt: Option<String> = None;
    #[cfg(feature = "neoforge")]
    let neoforge = args.neoforge;
    #[cfg(not(feature = "neoforge"))]
    let neoforge: Option<String> = None;
    #[cfg(feature = "forge")]
    let forge = args.forge;
    #[cfg(not(feature = "forge"))]
    let forge: Option<String> = None;

    if let Some(version) = args.version_id {
        // NeoForge and Forge releases belong to one game version
        for (loader, stored, given) in [
            ("NeoForge", &mut config.neoforge, &neoforge),
            ("Forge", &mut config.forge, &forge),
        ] {
            if config.version_id.as_ref() != Some(&version) && stored.is_some() && given.is_none() {
                *stored = Some("latest".into());
                eprintln!(
                    "{}: the latest {loader} for {version} will be used",
                    Status::Inf.for_stderr()
                );
            }
        }
        config.version_id = Some(version);
    }
    // One loader: the new one takes the place of the other
    if fabric.is_some() || quilt.is_some() || neoforge.is_some() || forge.is_some() {
        (config.fabric, config.quilt) = (fabric, quilt);
        (config.neoforge, config.forge) = (neoforge, forge);
    }
    if let Some(ram) = args.ram {
        config.ram = Some(ram);
    }
    if let Some(java) = args.java {
        config.java = Some(super::java_setting(java));
    }
    if let Some(profile) = args.profile {
        (config.username, config.profile) = (Some(profile), Some(true));
    }
    if let Some(username) = args.username {
        (config.username, config.profile) = (Some(username), None);
    }
    #[cfg(feature = "ely")]
    if args.ely {
        config.ely = Some(true);
    }
    if let Some(jvm_args) = args.jvm_args {
        config.jvm_args = Some(jvm_args);
    }
    if let Some(game_args) = args.game_args {
        config.game_args = Some(game_args);
    }

    #[cfg(feature = "resman-worlds")]
    if args.backup_worlds.is_some() {
        keep = args.backup_worlds;
    }
    if let Some(wrapper) = args.wrapper {
        settings.wrapper = Some(wrapper).filter(|w| !w.trim().is_empty());
    }
    settings.env.extend(args.env);
    args.stored.store(config, &mut settings);
    let changed = settings != stored
        || (!readable
            && args
                .unset
                .iter()
                .any(|f| matches!(f, Field::Wrapper | Field::Env | Field::Window)));
    if changed {
        settings
            .apply(&mut Default::default())
            .unwrap_or_else(|e| crate::cli::fail(e));
    }
    if *config == before && keep == kept && !changed && icon.is_none() {
        eprintln!("{}: nothing to change", Status::Inf.for_stderr());
        return;
    }
    if *config != before
        && let Err(e) = instances.save(&instance)
    {
        crate::cli::fail(e);
    }
    if changed && let Err(e) = instances.set_launch_settings(&args.name, &settings) {
        crate::cli::fail(e);
    }
    if keep != kept
        && let Err(e) = instances.set_world_backup_keep(&args.name, keep)
    {
        crate::cli::fail(e);
    }
    if let Some(icon) = icon
        && let Err(e) = super::set_icon(&instances, &args.name, icon.as_deref())
    {
        crate::cli::fail(e);
    }
    println!(
        "{}: updated '{}' ({})",
        Status::Ok.as_colored_str(),
        instance.name,
        super::summary(&instance)
    );
}
