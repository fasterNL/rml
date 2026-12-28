//! Installing what an instance is missing and starting it.

use std::io::{IsTerminal, Write};
use std::sync::OnceLock;
use std::sync::atomic::Ordering;

use musutils::types::Status;
use rmlib::core::run::{GameStream, build_command_with};
use rmlib::core::version::install::InstallEvent;
use rmlib::extra::instances::{
    InstanceError, Instances, LaunchOutput, PlayEvent, PlayOptions, launch_stoppable,
};
use rmlib::extra::profiles::{AccountWarning, DEFAULT_INSTANCE_FILE, ProfileError};
use tokio::sync::mpsc;

use super::{RunArgs, file_arg, quoted, warn_missing_libraries};
use crate::cli::text::{printable, sanitize};
#[cfg(feature = "discord")]
use crate::shared::discord::Game;

/// Like `eprintln!`, but a closed terminal is no reason to fail: the game may
/// still be running, and its end still has to be handled.
macro_rules! say {
    ($($arg:tt)*) => {
        {
            let _ = writeln!(std::io::stderr(), $($arg)*);
        }
    };
}

fn report(event: PlayEvent, show_progress: bool) {
    let task = Status::Task.for_stderr();
    let warn = Status::Warn.for_stderr();
    match event {
        PlayEvent::Account(warning) => eprintln!("{warn}: {}", printable(warning)),
        PlayEvent::ResolvingLoader(loader) => eprintln!("{task}: looking up the latest {loader}"),
        PlayEvent::InstallingMinecraft { version } => {
            eprintln!("{task}: installing Minecraft {}", sanitize(&version))
        }
        PlayEvent::InstallingLoader { loader, version } => {
            let version = sanitize(&version);
            eprintln!("{task}: installing {loader} {version}, this can take a few minutes")
        }
        PlayEvent::InstallingJava { major } => eprintln!("{task}: installing Java {major}"),
        PlayEvent::Install(InstallEvent::Progress {
            done,
            total,
            errors,
            ..
        }) if show_progress => {
            eprint!("\r{done}/{total} files, {errors} failed");
            if done == total {
                eprintln!();
            }
        }
        PlayEvent::MissingFiles(what) => {
            eprintln!("{warn}: {} is incomplete (offline)", sanitize(&what))
        }
        PlayEvent::ElyPatchMissing(path) => eprintln!(
            "{warn}: Ely.by is enabled but {} is missing",
            path.display()
        ),
        _ => {}
    }
}

mod signals {
    //! Ending by a signal without losing the time played: the game is stopped or
    //! waited for, then `rml run` exits with 128 plus the signal. The same signal
    //! again kills the game.

    use std::sync::Arc;
    use std::sync::atomic::{AtomicI32, Ordering};

    use rmlib::extra::instances::Stop;
    use tokio::sync::mpsc::Sender;

    /// Whether whoever started us wants the signal ignored, as `nohup` does.
    #[cfg(unix)]
    fn ignored(signal: libc::c_int) -> bool {
        // SAFETY: only reads the current action into a zeroed structure
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            libc::sigaction(signal, std::ptr::null(), &mut action) == 0
                && action.sa_sigaction == libc::SIG_IGN
        }
    }

    /// Returns where the number of the first signal received appears.
    #[cfg(unix)]
    pub fn watch(stops: Sender<Stop>) -> Arc<AtomicI32> {
        use std::time::{Duration, Instant};
        use tokio::signal::unix::{SignalKind, signal};

        /// For a game asked to end, when no one may be there to ask again.
        const GRACE: Duration = Duration::from_secs(30);

        let first = Arc::new(AtomicI32::new(0));
        for kind in [
            SignalKind::interrupt(),
            SignalKind::terminate(),
            SignalKind::hangup(),
        ] {
            let number = kind.as_raw_value();
            if ignored(number) {
                continue;
            }
            let Ok(mut stream) = signal(kind) else {
                continue;
            };
            let (stops, first) = (stops.clone(), Arc::clone(&first));
            tokio::spawn(async move {
                let mut last: Option<Instant> = None;
                while stream.recv().await.is_some() {
                    let _ = first.compare_exchange(0, number, Ordering::SeqCst, Ordering::SeqCst);
                    // Sent twice at once, as to a process and to its group, is once
                    if last.is_some_and(|at| at.elapsed() < Duration::from_millis(200)) {
                        continue;
                    }
                    let again = last.replace(Instant::now()).is_some();
                    let stops = stops.clone();
                    if again {
                        let _ = stops.send(Stop::Kill).await;
                        // Not in the game yet, as during a backup: leave anyway
                        tokio::spawn(async move {
                            tokio::time::sleep(Duration::from_secs(3)).await;
                            std::process::exit(128 + number);
                        });
                    } else {
                        let _ = stops.send(Stop::Terminate).await;
                        // Ctrl+C can be pressed again; a game saving its world is left to it
                        if number != libc::SIGINT {
                            tokio::spawn(async move {
                                tokio::time::sleep(GRACE).await;
                                let _ = stops.send(Stop::Kill).await;
                            });
                        }
                    }
                }
            });
        }
        first
    }

    /// The console sends Ctrl+C to the game as well.
    #[cfg(not(unix))]
    pub fn watch(stops: Sender<Stop>) -> Arc<AtomicI32> {
        let first = Arc::new(AtomicI32::new(0));
        let seen = Arc::clone(&first);
        tokio::spawn(async move {
            while tokio::signal::ctrl_c().await.is_ok() {
                let again = seen.swap(2, Ordering::SeqCst) != 0;
                let _ = stops
                    .send(if again { Stop::Kill } else { Stop::Terminate })
                    .await;
            }
        });
        first
    }
}

fn is_installed(args: &RunArgs, version: &str) -> bool {
    let versions = args.versions.clone().unwrap_or_else(|| {
        rmlib::core::config::Paths::load()
            .unwrap_or_else(|e| crate::cli::fail(e))
            .versions_pathbuf()
    });
    musutils::fs::expand(versions)
        .join(version)
        .join(format!("{version}.json"))
        .is_file()
}

/// Ends with a clear message if the positional names nothing that can be started.
pub fn check_target(args: &RunArgs) {
    // With a file the versions directory can be another, and a given JSON needs no
    // installed one; saving settings starts nothing
    if args.instance.is_some()
        || args.instance_file.is_some()
        || args.instance_output.is_some()
        || args.version_json.is_some()
    {
        return;
    }
    if let Some(target) = &args.target
        && !is_installed(args, target)
    {
        crate::cli::fail(format!(
            "'{target}' is neither an installed version nor an instance (see `rml instance list`; `rml versions install` installs a version)"
        ));
    }
}

/// The instance to start: the one of `--instance-name`, or the one the positional
/// names if no installed version has that name.
pub fn requested(args: &RunArgs) -> Option<String> {
    if let Some(name) = &args.instance_name {
        return Some(name.clone());
    }
    let target = args.target.as_ref()?;
    // With a settings file the positional is the version to use
    if args.instance.is_some() || args.instance_file.is_some() {
        return None;
    }
    let is_instance = Instances::load()
        .and_then(|instances| instances.dir(target))
        .is_ok_and(|dir| dir.join(DEFAULT_INSTANCE_FILE).is_file());
    if !is_instance {
        return None;
    }
    if is_installed(args, target) {
        eprintln!(
            "{}: '{target}' is both an installed version and an instance: starting the version; use --instance-name {} for the instance",
            Status::Warn.for_stderr(),
            quoted(target)
        );
        return None;
    }
    Some(target.clone())
}

pub async fn run(name: &str, args: RunArgs) {
    if args.game_path.is_some() {
        crate::cli::fail(
            "--game-path cannot be used with an instance: it is played in its own directory",
        );
    }
    if args.instance_output.is_some() {
        crate::cli::fail(
            "--instance-output cannot be used with an instance; change it with `rml instance edit`",
        );
    }
    let instances = super::super::instance::instances();
    let waits = super::super::instance::awaited(&instances, name);
    if waits > 0 {
        eprintln!(
            "{}: '{name}' lacks files of its modpack that only a browser may download ({waits}): {}",
            Status::Warn.for_stderr(),
            super::super::instance::finish(name)
        );
    }
    let mut options = PlayOptions::default();
    options.offline = args.offline;
    options.extras = args.extras.extras();
    options.overrides = super::settings(&args);
    // The positional, if any, named the instance
    options.overrides.version_id = None;
    options.uuid = args.uuid;
    options.token = args.token;
    options.xuid = args.xuid;
    options.version_json = file_arg(args.version_json.as_deref());
    options.client_jar = file_arg(args.jar.as_deref());
    let show_progress = std::io::stderr().is_terminal();
    let unreadable = OnceLock::new();
    #[cfg(feature = "discord")]
    let discord = match instances.get(name) {
        Ok(instance) if !args.just_command => {
            Game::of_instance(&instance, &options.overrides, options.offline)
        }
        _ => None,
    };
    let prepared = instances
        .prepare(name, &options, |event| {
            #[cfg(feature = "discord")]
            if let Some(discord) = &discord {
                discord.event(&event);
            }
            match event {
                PlayEvent::Account(AccountWarning::LoadFailed {
                    error: ProfileError::Unreadable(why),
                    ..
                }) => drop(unreadable.set(why)),
                event => report(event, show_progress),
            }
        })
        .await
        .unwrap_or_else(|e| match (&e, unreadable.get()) {
            (InstanceError::ProfileMissing { kind, .. }, Some(why)) => {
                crate::cli::fail(super::unreadable(why, *kind))
            }
            _ => crate::cli::fail(e),
        });
    if let Some(json) = &prepared.options.version_json {
        warn_missing_libraries(json, &prepared.options.libs_path);
    }

    if args.just_command {
        // `true` keeps messages off stdout: it carries only the command
        match build_command_with(&prepared.options, &prepared.extras, true) {
            Ok(command) => println!("{command}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    let log = args.log_file.as_deref();
    say!(
        "{}: game log: {}",
        Status::Inf.for_stderr(),
        log.unwrap_or(&prepared.latest_log).display()
    );
    say!("{}: starting '{name}'", Status::Task.for_stderr());
    #[cfg(feature = "discord")]
    if let Some(discord) = &discord {
        discord.started(&prepared.options);
    }
    let (sender, mut stops) = mpsc::channel(4);
    let signal = signals::watch(sender);
    let result = launch_stoppable(
        &prepared,
        log,
        |output| match output {
            LaunchOutput::Line(line) => {
                #[cfg(feature = "discord")]
                if let Some(discord) = &discord {
                    discord.line(&line.text);
                }
                if log.is_none() {
                    // A closed terminal must not stop the launcher while the game runs
                    let _ = match line.stream {
                        GameStream::Stdout => {
                            writeln!(std::io::stdout(), "{}", sanitize(&line.text))
                        }
                        GameStream::Stderr => {
                            writeln!(std::io::stderr(), "{}", sanitize(&line.text))
                        }
                    };
                }
            }
            LaunchOutput::LogFailed { path, error } => say!(
                "{}: cannot write {}: {error}",
                Status::Warn.for_stderr(),
                path.display()
            ),
            #[cfg(feature = "resman-worlds")]
            LaunchOutput::WorldsRecovered(recovery) => {
                crate::cli::commands::resman::worlds::report_recovery(recovery)
            }
            #[cfg(feature = "resman-worlds")]
            LaunchOutput::WorldBackedUp(backup) => {
                say!(
                    "{}: world '{}' backed up as {}",
                    Status::Inf.for_stderr(),
                    sanitize(&backup.world),
                    backup.id
                );
                for path in &backup.skipped {
                    say!(
                        "{}: not in the backup (a link or special file): {}",
                        Status::Warn.for_stderr(),
                        printable(path.display())
                    );
                }
            }
            _ => {}
        },
        &mut stops,
    )
    .await;
    #[cfg(feature = "discord")]
    if let Some(discord) = &discord {
        discord.close();
    }
    // The signal that ended the game may still be on its way to us
    if !matches!(&result, Ok(status) if status.success()) {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let signal = signal.load(Ordering::SeqCst);
    if signal != 0 {
        say!("{}: stopped by a signal", Status::Inf.for_stderr());
        std::process::exit(128 + signal);
    }
    match result {
        Ok(status) if !status.success() => {
            // A status prints as "exit status: 3": not to be introduced twice
            let how = match status.code() {
                Some(code) => format!("status: {code}"),
                None => status.to_string(),
            };
            say!(
                "{}: game process exited with {how}",
                Status::Err.for_stderr()
            );
            say!(
                "{}: to find the cause run: rml crash {}",
                Status::Inf.for_stderr(),
                quoted(name)
            );
            std::process::exit(status.code().unwrap_or(1))
        }
        Ok(status) => say!(
            "{}: game process exited successfully: {status}",
            Status::Ok.for_stderr()
        ),
        #[cfg(feature = "resman-worlds")]
        Err(e @ rmlib::extra::instances::InstanceError::WorldBackup(_)) => {
            crate::cli::fail(format!(
                "{e}; the game was not started (turn the backup off with `rml instance edit {} --unset backup-worlds`)",
                quoted(name)
            ))
        }
        Err(e) => crate::cli::fail(e),
    }
}
