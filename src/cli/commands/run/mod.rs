//! `rml run`: an installed version ([`version`]) or an instance ([`instance`]).

#[cfg(feature = "instances")]
mod instance;
mod version;

use std::io::Write;
use std::path::{Path, PathBuf};

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
#[cfg(feature = "profiles")]
use rmlib::extra::profiles::{InstanceConfig, ProfileKind};

use super::launch_args::LaunchExtraArgs;

#[derive(Args, Debug)]
pub struct RunArgs {
    #[cfg_attr(feature = "instances", arg(
        value_name = "VERSION|INSTANCE",
        help = "Installed version ID (e.g., 1.20.4) or instance name; a version wins",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::run_targets)
    ))]
    #[cfg_attr(not(feature = "instances"), arg(
        value_name = "VERSION",
        help = "Game version ID to run (e.g., 1.20.4)",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions)
    ))]
    pub target: Option<String>,

    #[cfg(feature = "instances")]
    #[arg(
        long = "instance-name",
        value_name = "NAME",
        conflicts_with_all = ["target", "instance", "instance_file", "instance_output", "game_path"],
        help = "Start this instance, installing what it is missing",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance_name: Option<String>,

    #[cfg(feature = "instances")]
    #[arg(
        long,
        value_name = "DIR",
        help = "Directory holding the instances (default: instances_path from config)"
    )]
    pub instances: Option<PathBuf>,

    #[cfg(feature = "instances")]
    #[arg(
        long,
        help = "Instances only: neither refresh tokens nor install anything"
    )]
    pub offline: bool,

    #[arg(
        long,
        value_name = "PATH",
        help = "Client JAR to start instead of the installed one, for this launch",
        add = ArgValueCompleter::new(crate::cli::completion::jar_files)
    )]
    pub jar: Option<PathBuf>,

    #[arg(
        long,
        visible_alias = "json",
        value_name = "PATH",
        help = "Version JSON to use instead of the installed one; a JAR of the same name beside it is used too",
        add = ArgValueCompleter::new(crate::cli::completion::json_files)
    )]
    pub version_json: Option<PathBuf>,

    #[arg(
        short,
        long,
        help = "Amount of RAM allocated for JVM (e.g., 4G or 3500M)",
        add = ArgValueCompleter::new(crate::cli::completion::memory_sizes)
    )]
    pub ram: Option<String>,

    #[arg(short = 'u', long, help = "Player nickname")]
    pub username: Option<String>,

    #[arg(long, help = "Player UUID")]
    pub uuid: Option<String>,

    #[arg(long, help = "Authentication access token")]
    pub token: Option<String>,

    #[arg(long, help = "Xbox User ID")]
    pub xuid: Option<String>,

    #[cfg(feature = "ely")]
    #[arg(
        short = 'e',
        long,
        conflicts_with = "no_ely",
        help = "Enable Ely.by skin system / authentication"
    )]
    pub ely: bool,

    #[cfg(feature = "ely")]
    #[arg(
        long = "no-ely",
        conflicts_with = "ely",
        help = "Disable Ely.by for this launch"
    )]
    pub no_ely: bool,

    #[cfg(feature = "profiles")]
    #[arg(
        short = 'p',
        long,
        conflicts_with = "no_profile",
        num_args = 0..=1,
        default_missing_value = "",
        help = "Load a saved profile, optionally by name",
        add = ArgValueCompleter::new(crate::cli::completion::profile_names)
    )]
    pub profile: Option<String>,

    #[cfg(feature = "profiles")]
    #[arg(
        long = "no-profile",
        conflicts_with = "profile",
        help = "Disable loading a profile for this launch"
    )]
    pub no_profile: bool,

    #[cfg(feature = "profiles")]
    #[arg(
        long = "auth-path",
        value_name = "DIR",
        help = "Directory holding saved profiles (default: auth_path from config)"
    )]
    pub auth_path: Option<PathBuf>,

    #[cfg(feature = "profiles")]
    #[arg(
        long,
        value_name = "DIR",
        conflicts_with = "instance_file",
        help = "Load launch settings from <DIR>/rml.json (uses DIR as game_path when unset)"
    )]
    pub instance: Option<PathBuf>,

    #[cfg(feature = "profiles")]
    #[arg(
        long = "instance-file",
        value_name = "PATH",
        conflicts_with = "instance",
        help = "Load launch settings from an explicit JSON file"
    )]
    pub instance_file: Option<PathBuf>,

    #[cfg(feature = "profiles")]
    #[arg(
        long = "instance-output",
        value_name = "PATH",
        num_args = 0..=1,
        default_missing_value = "",
        help = "Save the launch settings to a JSON file and exit (default: <game_path>/rml.json)"
    )]
    pub instance_output: Option<String>,

    #[arg(
        short = 'b',
        long,
        conflicts_with = "no_betafix",
        help = "Apply the Betacraft / ely.by fix for pre-1.6 versions"
    )]
    pub betafix: bool,

    #[arg(
        long = "no-betafix",
        conflicts_with = "betafix",
        help = "Disable the Betacraft fix for this launch"
    )]
    pub no_betafix: bool,

    #[arg(
        long = "just-command",
        help = "Print the launch command instead of starting the game (an instance first gets what it is missing)"
    )]
    pub just_command: bool,

    #[arg(
        long,
        value_name = "PATH",
        help = "Write game stdout and stderr to this file"
    )]
    pub log_file: Option<PathBuf>,

    #[arg(
        long,
        value_name = "JVM_ARGS",
        allow_hyphen_values = true,
        help = "Additional JVM arguments; quote an argument with spaces",
        add = ArgValueCompleter::new(crate::cli::completion::jvm_args)
    )]
    pub jvm_args: Option<String>,

    #[arg(
        long,
        value_name = "GAME_ARGS",
        allow_hyphen_values = true,
        help = "Additional game arguments; quote an argument with spaces",
        add = ArgValueCompleter::new(crate::cli::completion::game_args)
    )]
    pub game_args: Option<String>,

    #[arg(
        long,
        value_name = "VERSIONS_PATH",
        help = "Path to the versions directory where JSON and client JAR are stored"
    )]
    pub versions: Option<PathBuf>,

    #[arg(
        long,
        value_name = "ASSETS_PATH",
        help = "Path to the assets directory"
    )]
    pub assets: Option<PathBuf>,

    #[arg(
        long,
        value_name = "LIBS_PATH",
        help = "Path to the libraries directory"
    )]
    pub libs: Option<PathBuf>,

    #[arg(
        short,
        long,
        value_name = "GAME_PATH",
        help = "Path to the game directory (working directory for launch), created if missing"
    )]
    pub game_path: Option<PathBuf>,

    #[arg(
        short,
        long,
        value_name = "SPAWN_PATH",
        help = "Path to the directory from which the game is launched"
    )]
    pub spawn_path: Option<PathBuf>,

    #[arg(
        long,
        value_name = "RUNTIME_OR_PATH",
        help = "Java runtime name from `rml java list`, executable path, or command on PATH",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::java_runtimes)
    )]
    pub java: Option<PathBuf>,

    #[cfg(feature = "fabric")]
    #[cfg_attr(feature = "quilt", arg(conflicts_with = "quilt"))]
    #[cfg_attr(feature = "neoforge", arg(conflicts_with = "neoforge"))]
    #[cfg_attr(feature = "forge", arg(conflicts_with = "forge"))]
    #[arg(
        long,
        value_name = "FABRIC_VERSION",
        help = "Specify Fabric Loader version to run",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_fabric_versions)
    )]
    pub fabric: Option<String>,

    #[cfg(feature = "quilt")]
    #[cfg_attr(feature = "neoforge", arg(conflicts_with = "neoforge"))]
    #[cfg_attr(feature = "forge", arg(conflicts_with = "forge"))]
    #[arg(
        long,
        value_name = "QUILT_VERSION",
        help = "Specify Quilt Loader version to run",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_quilt_versions)
    )]
    pub quilt: Option<String>,

    #[cfg(feature = "neoforge")]
    #[cfg_attr(feature = "fabric", arg(conflicts_with = "fabric"))]
    #[arg(
        long,
        value_name = "NEOFORGE_VERSION",
        help = "Specify NeoForge version to run",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_neoforge_versions)
    )]
    pub neoforge: Option<String>,

    #[cfg(feature = "forge")]
    #[cfg_attr(feature = "neoforge", arg(conflicts_with = "neoforge"))]
    #[arg(
        long,
        value_name = "FORGE_VERSION",
        help = "Specify Forge version to run",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_forge_versions)
    )]
    pub forge: Option<String>,

    #[command(flatten)]
    pub extras: LaunchExtraArgs,
}

pub async fn handler(args: RunArgs) {
    #[cfg(feature = "instances")]
    {
        if let Some(dir) = &args.instances {
            let mut overrides = rmlib::core::config::path_overrides();
            overrides.instances = Some(musutils::fs::expand(dir));
            rmlib::core::config::set_path_overrides(overrides);
        }
        if let Some(name) = instance::requested(&args) {
            return instance::run(&name, args).await;
        }
        if args.offline {
            // Most likely a mistyped name
            crate::cli::fail(match &args.target {
                Some(name) => format!("--offline is for instances, and '{name}' is not one"),
                None => "--offline needs an instance to start".to_string(),
            });
        }
        instance::check_target(&args);
    }
    version::run(args).await;
}

/// A path of the flags as the library takes it.
fn file_arg(path: Option<&Path>) -> Option<String> {
    path.map(|path| match path.to_str() {
        Some(path) => path.to_string(),
        None => crate::cli::fail(format!("path is not UTF-8: {}", path.display())),
    })
}

/// A name or path as one shell word.
pub fn quoted(word: &str) -> String {
    if word
        .chars()
        .all(|c| c.is_alphanumeric() || "-_./".contains(c))
    {
        word.to_string()
    } else if cfg!(windows) {
        format!("\"{word}\"")
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// Names the command that saves the login anew; a closed password store has its own advice.
#[cfg(feature = "profiles")]
fn unreadable(why: &str, kind: ProfileKind) -> String {
    if !why.ends_with("sign in again") {
        return why.to_string();
    }
    let login = match kind {
        ProfileKind::Ms => "rml login ms login --save",
        ProfileKind::Ely => "rml login ely --ask --save",
    };
    format!("{why} with `{login}`")
}

/// A plain run leaves out what is not on disk without a word.
fn warn_missing_libraries(version_json: &str, libs: &str) {
    // A file that cannot be read stops the launch itself
    let Ok(missing @ 1..) = rmlib::core::run::missing_libraries(version_json, libs) else {
        return;
    };
    let _ = writeln!(
        std::io::stderr(),
        "{}: {missing} libraries of {version_json} are missing; run `rml versions install --version-json {}`",
        Status::Warn.for_stderr(),
        quoted(version_json)
    );
}

/// What the flags say, over the settings of an instance or a file.
#[cfg(feature = "profiles")]
fn settings(args: &RunArgs) -> InstanceConfig {
    let cli_ely: Option<bool> = {
        #[cfg(feature = "ely")]
        {
            if args.no_ely {
                Some(false)
            } else if args.ely {
                Some(true)
            } else {
                None
            }
        }
        #[cfg(not(feature = "ely"))]
        {
            None
        }
    };
    let cli_betafix = if args.no_betafix {
        Some(false)
    } else if args.betafix {
        Some(true)
    } else {
        None
    };
    let cli_profile = if args.no_profile {
        Some(false)
    } else if args.profile.is_some() {
        Some(true)
    } else {
        None
    };

    #[cfg(feature = "fabric")]
    let cli_fabric = args.fabric.clone();
    #[cfg(not(feature = "fabric"))]
    let cli_fabric: Option<String> = None;

    #[cfg(feature = "quilt")]
    let cli_quilt = args.quilt.clone();
    #[cfg(not(feature = "quilt"))]
    let cli_quilt: Option<String> = None;

    #[cfg(feature = "neoforge")]
    let cli_neoforge = args.neoforge.clone();
    #[cfg(not(feature = "neoforge"))]
    let cli_neoforge: Option<String> = None;

    #[cfg(feature = "forge")]
    let cli_forge = args.forge.clone();
    #[cfg(not(feature = "forge"))]
    let cli_forge: Option<String> = None;

    InstanceConfig {
        version_id: args.target.clone(),
        ram: args.ram.clone(),
        username: args
            .profile
            .as_ref()
            .filter(|n| !n.is_empty())
            .cloned()
            .or_else(|| args.username.clone()),
        ely: cli_ely,
        betafix: cli_betafix,
        profile: cli_profile,
        jvm_args: args.jvm_args.clone(),
        game_args: args.game_args.clone(),
        versions: args.versions.clone(),
        assets: args.assets.clone(),
        libs: args.libs.clone(),
        game_path: args.game_path.clone(),
        spawn_path: args.spawn_path.clone(),
        java: args.java.clone(),
        fabric: cli_fabric,
        quilt: cli_quilt,
        neoforge: cli_neoforge,
        forge: cli_forge,
        auth_path: args.auth_path.clone(),
    }
}

#[cfg(all(test, feature = "profiles"))]
mod tests {
    use super::*;

    #[test]
    fn only_a_lost_login_is_to_be_saved_anew() {
        let closed = "x.json cannot be decrypted: the system password store is not available \
                      (it is locked); start or unlock it and try again";
        assert_eq!(unreadable(closed, ProfileKind::Ms), closed);
        assert_eq!(
            unreadable("it is damaged; sign in again", ProfileKind::Ely),
            "it is damaged; sign in again with `rml login ely --ask --save`"
        );
    }
}
