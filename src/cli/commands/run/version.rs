//! Starting an installed version with the settings of the flags and a file.

use std::path::PathBuf;

use musutils::types::Status;
use rmlib::core::config;
use rmlib::core::run::{
    LaunchExtras, LaunchFiles, LaunchOptions, build_command_with, launch_files, prepare_log_config,
    run_client_to_log_with, run_client_with, split_args,
};

use super::{RunArgs, file_arg, warn_missing_libraries};

#[cfg(feature = "profiles")]
use rmlib::extra::profiles::{
    Account, AccountWarning, DEFAULT_USERNAME, InstanceConfig, ProfileError, ProfileKind,
    default_account_at, find_profile, instance_default_path, load_instance, save_instance,
};

#[cfg(feature = "profiles")]
use crate::cli::text::printable;
use crate::cli::text::sanitize_lines;

#[allow(dead_code)]
struct LaunchValues {
    version_id: String,
    ram: String,
    username: String,
    profile_name: Option<String>,
    uuid: String,
    token: String,
    xuid: String,
    ely_flag: bool,
    betafix_flag: bool,
    jvm_args: Option<String>,
    game_args: Option<String>,
    versions: PathBuf,
    assets: PathBuf,
    libs: PathBuf,
    game_path: PathBuf,
    spawn_path: PathBuf,
    java: Option<PathBuf>,
    fabric: Option<String>,
    quilt: Option<String>,
    neoforge: Option<String>,
    forge: Option<String>,
    version_json: Option<String>,
    client_jar: Option<String>,
}

/// The version to start and the files given for it; `None` if neither says which.
fn files(args: &RunArgs, version_id: Option<String>) -> Option<LaunchFiles> {
    if args.jar.is_none() && args.version_json.is_none() {
        return version_id.map(|version_id| LaunchFiles {
            version_id,
            version_json: None,
            client_jar: None,
        });
    }
    let files = launch_files(
        version_id.as_deref(),
        file_arg(args.version_json.as_deref()).as_deref(),
        file_arg(args.jar.as_deref()).as_deref(),
    );
    Some(files.unwrap_or_else(|e| crate::cli::fail(e)))
}

pub async fn run(args: RunArgs) {
    #[cfg(feature = "profiles")]
    let resolved = resolve_with_instance(&args).await;
    #[cfg(not(feature = "profiles"))]
    let resolved = resolve_plain(&args);

    let Some(v) = resolved else {
        return;
    };
    let extras = args.extras.extras();
    #[cfg(feature = "instances")]
    let extras = with_stored_settings(&args, extras);
    do_launch(v, extras, args.just_command, args.log_file).await;
}

/// The wrapper, variables and window size of the file given with `--instance`.
#[cfg(feature = "instances")]
fn with_stored_settings(args: &RunArgs, mut extras: LaunchExtras) -> LaunchExtras {
    let path = match (&args.instance, &args.instance_file) {
        (Some(dir), _) => instance_default_path(dir),
        (None, Some(path)) => path.clone(),
        (None, None) => return extras,
    };
    // A file that cannot be loaded was already reported
    if load_instance(&path).is_err() {
        return extras;
    }
    rmlib::extra::instances::load_launch_settings(&path)
        .and_then(|settings| settings.apply(&mut extras))
        .unwrap_or_else(|e| crate::cli::fail(e));
    extras
}

#[cfg(not(feature = "profiles"))]
fn resolve_plain(args: &RunArgs) -> Option<LaunchValues> {
    let Some(LaunchFiles {
        version_id,
        version_json,
        client_jar,
    }) = files(args, args.target.clone())
    else {
        eprintln!("{}: version id is required", Status::Err.as_colored_str());
        std::process::exit(1);
    };

    #[cfg(feature = "ely")]
    let ely_flag = args.ely;
    #[cfg(not(feature = "ely"))]
    let ely_flag = false;

    let betafix_flag = args.betafix && !args.no_betafix;

    #[cfg(feature = "fabric")]
    let fabric = args.fabric.clone();
    #[cfg(not(feature = "fabric"))]
    let fabric: Option<String> = None;

    #[cfg(feature = "quilt")]
    let quilt = args.quilt.clone();
    #[cfg(not(feature = "quilt"))]
    let quilt: Option<String> = None;

    #[cfg(feature = "neoforge")]
    let neoforge = args.neoforge.clone();
    #[cfg(not(feature = "neoforge"))]
    let neoforge: Option<String> = None;

    #[cfg(feature = "forge")]
    let forge = args.forge.clone();
    #[cfg(not(feature = "forge"))]
    let forge: Option<String> = None;

    let versions = args.versions.clone().unwrap_or_else(|| {
        PathBuf::from(config::get_versions_path().unwrap_or_else(|e| crate::cli::fail(e)))
    });
    let assets = args.assets.clone().unwrap_or_else(|| {
        PathBuf::from(config::get_assets_path().unwrap_or_else(|e| crate::cli::fail(e)))
    });
    let libs = args.libs.clone().unwrap_or_else(|| {
        PathBuf::from(config::get_libs_path().unwrap_or_else(|e| crate::cli::fail(e)))
    });
    let game_path = args
        .game_path
        .clone()
        .unwrap_or_else(|| musutils::fs::expand("~/.minecraft"));
    let spawn_path = args.spawn_path.clone().unwrap_or_else(|| game_path.clone());

    Some(LaunchValues {
        version_id,
        ram: args.ram.clone().unwrap_or_else(|| "4G".to_string()),
        username: args
            .username
            .clone()
            .unwrap_or_else(|| "MusPlayer".to_string()),
        profile_name: None,
        uuid: args
            .uuid
            .clone()
            .unwrap_or_else(|| "00000000-0000-0000-0000-000000000000".to_string()),
        token: args.token.clone().unwrap_or_else(|| "null".to_string()),
        xuid: args.xuid.clone().unwrap_or_else(|| "noxuid".to_string()),
        ely_flag,
        betafix_flag,
        jvm_args: args.jvm_args.clone(),
        game_args: args.game_args.clone(),
        versions,
        assets,
        libs,
        game_path,
        spawn_path,
        java: args.java.clone(),
        fabric,
        quilt,
        neoforge,
        forge,
        version_json,
        client_jar,
    })
}

/// Takes what the flags do not say from a file. A loader of the flags takes the
/// place of the one there.
#[cfg(feature = "profiles")]
fn add_missing(config: &mut InstanceConfig, mut base: InstanceConfig) {
    if config.has_loader() {
        base.clear_loader();
    }
    config.merge_missing_from(&base);
}

/// Saved over, the file would lose what it holds.
#[cfg(feature = "profiles")]
fn not_saved(path: &std::path::Path, error: ProfileError) -> ! {
    let file = path.display();
    crate::cli::fail(format!("{file} cannot be read: {error}; nothing was saved"))
}

/// A launch goes on without the file.
#[cfg(feature = "profiles")]
fn not_loaded(args: &RunArgs, path: &std::path::Path, error: ProfileError) {
    if args.instance_output.is_some() && path.exists() {
        not_saved(path, error);
    }
    let file = path.display();
    eprintln!(
        "{}: failed to load instance {file}: {}",
        Status::Warn.as_colored_str(),
        printable(error)
    );
}

#[cfg(feature = "profiles")]
async fn resolve_with_instance(args: &RunArgs) -> Option<LaunchValues> {
    let mut cfg = super::settings(args);

    if let Some(dir) = &args.instance {
        let path = instance_default_path(dir);
        match load_instance(&path) {
            // Saved again, they stay as they are written
            Ok(base) if args.instance_output.is_some() => add_missing(&mut cfg, base),
            Ok(base) => add_missing(&mut cfg, base.resolved_in(&musutils::fs::expand(dir))),
            Err(e) => not_loaded(args, &path, e),
        }
        if cfg.game_path.is_none() {
            cfg.game_path = Some(dir.clone());
        }
    } else if let Some(path) = &args.instance_file {
        match load_instance(path) {
            Ok(base) => add_missing(&mut cfg, base),
            Err(e) => not_loaded(args, path, e),
        }
    }

    if let Some(out) = &args.instance_output {
        if args.extras.wrapper.is_some() || !args.extras.env.is_empty() {
            eprintln!(
                "{}: --wrapper and --env are not saved here; use `rml instance edit`",
                Status::Warn.as_colored_str()
            );
        }
        if args.jar.is_some() || args.version_json.is_some() {
            eprintln!(
                "{}: --jar and --version-json are not saved: they are for one launch",
                Status::Warn.as_colored_str()
            );
        }
        let game_path = cfg
            .game_path
            .clone()
            .unwrap_or_else(|| musutils::fs::expand("~/.minecraft"));
        let out_path = if out.is_empty() {
            instance_default_path(&game_path)
        } else {
            PathBuf::from(out)
        };
        if out_path.exists()
            && let Err(e) = load_instance(&out_path)
        {
            not_saved(&out_path, e);
        }
        match save_instance(&out_path, &cfg) {
            Ok(()) => println!(
                "{}: instance saved to {}",
                Status::Ok.as_colored_str(),
                printable(out_path.display())
            ),
            Err(e) => {
                eprintln!(
                    "{}: failed to save instance: {}",
                    Status::Err.as_colored_str(),
                    printable(e)
                );
                std::process::exit(1);
            }
        }
        return None;
    }

    let Some(LaunchFiles {
        version_id,
        version_json,
        client_jar,
    }) = files(args, cfg.version_id.clone())
    else {
        eprintln!(
            "{}: no version id (pass <VERSION_ID> or use --instance)",
            Status::Err.as_colored_str()
        );
        std::process::exit(1);
    };

    // As `Instances::prepare` does for an instance
    if cfg.username.is_none() && args.uuid.is_none() && args.token.is_none() && args.xuid.is_none()
    {
        let default = default_account_at(cfg.auth_path.as_deref())
            .unwrap_or_else(|e| crate::cli::fail(format!("default account: {e}")));
        if let Some(account) = default {
            cfg.apply_default_account(&account);
        }
    }

    let profile_enabled = cfg.profile.unwrap_or(false);
    let profile_ely = cfg.ely.unwrap_or(false);
    let profile = if profile_enabled {
        let lookup_username = cfg
            .username
            .clone()
            .unwrap_or_else(|| DEFAULT_USERNAME.to_string());
        let kind = if profile_ely {
            ProfileKind::Ely
        } else {
            ProfileKind::Ms
        };
        find_profile(
            cfg.auth_path.as_deref(),
            kind,
            &lookup_username,
            true,
            |warning| match warning {
                AccountWarning::LoadFailed {
                    error: ProfileError::Unreadable(why),
                    ..
                } => crate::cli::fail(super::unreadable(&why, kind)),
                _ => eprintln!("{}: {}", Status::Warn.as_colored_str(), printable(warning)),
            },
        )
        .await
    } else {
        None
    };
    if profile_enabled && profile.is_none() {
        eprintln!(
            "{}: profile not found; falling back to CLI values / defaults",
            Status::Warn.as_colored_str()
        );
    }

    let Account {
        username,
        uuid,
        token,
        xuid,
        profile_name,
    } = Account::resolve(
        cfg.username.clone(),
        args.uuid.clone(),
        args.token.clone(),
        args.xuid.clone(),
        profile.as_ref(),
    );

    #[cfg(feature = "ely")]
    let ely_flag = cfg.ely.unwrap_or(false);
    #[cfg(not(feature = "ely"))]
    let ely_flag = false;

    let betafix_flag = cfg.betafix.unwrap_or(false);

    #[cfg(feature = "fabric")]
    let fabric = cfg.fabric.clone();
    #[cfg(not(feature = "fabric"))]
    let fabric: Option<String> = None;

    #[cfg(feature = "quilt")]
    let quilt = cfg.quilt.clone();
    #[cfg(not(feature = "quilt"))]
    let quilt: Option<String> = None;

    #[cfg(feature = "neoforge")]
    let neoforge = cfg.neoforge.clone();
    #[cfg(not(feature = "neoforge"))]
    let neoforge: Option<String> = None;

    #[cfg(feature = "forge")]
    let forge = cfg.forge.clone();
    #[cfg(not(feature = "forge"))]
    let forge: Option<String> = None;

    let versions = cfg.versions.clone().unwrap_or_else(|| {
        PathBuf::from(config::get_versions_path().unwrap_or_else(|e| crate::cli::fail(e)))
    });
    let assets = cfg.assets.clone().unwrap_or_else(|| {
        PathBuf::from(config::get_assets_path().unwrap_or_else(|e| crate::cli::fail(e)))
    });
    let libs = cfg.libs.clone().unwrap_or_else(|| {
        PathBuf::from(config::get_libs_path().unwrap_or_else(|e| crate::cli::fail(e)))
    });
    let game_path = cfg
        .game_path
        .clone()
        .unwrap_or_else(|| musutils::fs::expand("~/.minecraft"));
    let spawn_path = cfg.spawn_path.clone().unwrap_or_else(|| game_path.clone());

    Some(LaunchValues {
        version_id,
        ram: cfg.ram.clone().unwrap_or_else(|| "4G".to_string()),
        profile_name,
        username,
        uuid,
        token,
        xuid,
        ely_flag,
        betafix_flag,
        jvm_args: cfg.jvm_args.clone(),
        game_args: cfg.game_args.clone(),
        versions,
        assets,
        libs,
        game_path,
        spawn_path,
        java: cfg.java.clone(),
        fabric,
        quilt,
        neoforge,
        forge,
        version_json,
        client_jar,
    })
}

async fn do_launch(
    v: LaunchValues,
    extras: LaunchExtras,
    just_command: bool,
    log_file: Option<PathBuf>,
) {
    let custom_jvm_args = parse_args("--jvm-args", v.jvm_args.as_deref());
    let custom_game_args = parse_args("--game-args", v.game_args.as_deref());
    let configured_runtime = config::Paths::load()
        .ok()
        .map(|paths| paths.runtime_pathbuf());
    let java_path = v.java.as_ref().map(|selection| {
        let selection = selection.to_string_lossy();
        rmlib::core::java::resolve_java(
            &selection,
            configured_runtime
                .as_deref()
                .unwrap_or_else(|| std::path::Path::new("")),
        )
        .unwrap_or_else(|error| {
            eprintln!(
                "{}: {}",
                Status::Err.as_colored_str(),
                sanitize_lines(&error.to_string())
            );
            std::process::exit(1);
        })
        .to_string_lossy()
        .into_owned()
    });
    let opts = LaunchOptions {
        native_path: v
            .libs
            .join("natives")
            .join(&v.version_id)
            .to_string_lossy()
            .into_owned(),
        version_id: v.version_id,
        fabric_version: v.fabric,
        quilt_version: v.quilt,
        neoforge_version: v.neoforge,
        forge_version: v.forge,
        ram_count: v.ram,
        username: v.username,
        profile_name: v.profile_name,
        uuid: v.uuid,
        xuid: v.xuid,
        token: v.token,
        ely: v.ely_flag,
        betafix: v.betafix_flag,
        versions_path: v.versions.to_string_lossy().into_owned(),
        assets_path: v.assets.to_string_lossy().into_owned(),
        libs_path: v.libs.to_string_lossy().into_owned(),
        game_path: v.game_path.to_string_lossy().into_owned(),
        spawn_path: Some(v.spawn_path.to_string_lossy().into_owned()),
        java_path,
        // A broken config only means no installed Java is looked for
        runtime_path: configured_runtime.map(|path| path.to_string_lossy().into_owned()),
        custom_jvm_args,
        custom_game_args,
        version_json: v.version_json,
        client_jar: v.client_jar,
    };

    if let Some(json) = &opts.version_json {
        warn_missing_libraries(json, &opts.libs_path);
    }
    if let Some(path) = &log_file {
        eprintln!(
            "{}: game log: {}",
            Status::Inf.as_colored_str(),
            path.display()
        );
    }

    if just_command {
        let command = match prepare_log_config(&opts).await {
            Ok(()) => build_command_with(&opts, &extras, just_command),
            Err(e) => Err(e),
        };
        match command {
            Ok(command) => println!("{command}"),
            Err(e) => {
                eprintln!(
                    "{}: {}",
                    Status::Err.as_colored_str(),
                    sanitize_lines(&e.to_string())
                );
                std::process::exit(1);
            }
        }
        return;
    }

    // Java does not start from a missing directory
    let game_dir = musutils::fs::expand(&opts.game_path);
    if let Err(e) = std::fs::create_dir_all(&game_dir) {
        crate::cli::fail(format!(
            "could not create game directory {}: {e}",
            game_dir.display()
        ));
    }

    eprintln!(
        "{}: starting Java with the selected launch configuration",
        Status::Task.as_colored_str()
    );
    let game = async {
        if let Some(path) = log_file {
            run_client_to_log_with(&opts, &extras, &path).await
        } else {
            run_client_with(&opts, &extras).await
        }
    };
    #[cfg(feature = "discord")]
    let result = {
        let discord = crate::shared::discord::Game::of_version(&opts);
        match &discord {
            Some(discord) => {
                let dir = musutils::fs::expand(opts.spawn_dir());
                let result = discord.beside(game, &dir).await;
                discord.close();
                result
            }
            None => game.await,
        }
    };
    #[cfg(not(feature = "discord"))]
    let result = game.await;
    match result {
        Ok(status) if !status.success() => {
            eprintln!(
                "{}: game process exited with status: {status}",
                Status::Err.as_colored_str()
            );
            std::process::exit(status.code().unwrap_or(1))
        }
        Ok(status) => eprintln!(
            "{}: game process exited successfully: {status}",
            Status::Ok.as_colored_str()
        ),
        Err(e) => {
            eprintln!(
                "{}: {}",
                Status::Err.as_colored_str(),
                sanitize_lines(&e.to_string())
            );
            std::process::exit(1);
        }
    }
}

// The value may come from the flag or from rml.json
fn parse_args(flag: &str, args: Option<&str>) -> Vec<String> {
    split_args(args.unwrap_or(""))
        .unwrap_or_else(|e| crate::cli::fail(format!("invalid {flag}: {e}")))
}
