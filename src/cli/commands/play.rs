use std::io::{IsTerminal, Write};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::core::run::{GameStream, build_command_with};
use rmlib::core::version::install::InstallEvent;
use rmlib::extra::instances::{
    InstanceError, LaunchOutput, PlayEvent, PlayOptions, launch_stoppable,
};
use tokio::sync::mpsc;

use super::launch_args::LaunchExtraArgs;

/// Like `eprintln!`, but a closed terminal is no reason to fail: the game may
/// still be running, and its end still has to be handled.
macro_rules! say {
    ($($arg:tt)*) => {
        {
            let _ = writeln!(std::io::stderr(), $($arg)*);
        }
    };
}

#[derive(Args, Debug)]
pub struct PlayArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[command(flatten)]
    pub extras: LaunchExtraArgs,

    #[arg(
        long = "just-command",
        help = "Install what is missing and print the launch command"
    )]
    pub just_command: bool,

    #[arg(
        long,
        value_name = "PATH",
        help = "Write game output to this file instead of the terminal"
    )]
    pub log_file: Option<PathBuf>,

    #[arg(long, help = "Neither refresh tokens nor install anything")]
    pub offline: bool,
}

fn report(event: PlayEvent, show_progress: bool) {
    let task = Status::Task.for_stderr();
    let warn = Status::Warn.for_stderr();
    match event {
        PlayEvent::Account(warning) => eprintln!("{warn}: {warning}"),
        PlayEvent::ResolvingLoader(loader) => eprintln!("{task}: looking up the latest {loader}"),
        PlayEvent::InstallingMinecraft { version } => {
            eprintln!("{task}: installing Minecraft {version}")
        }
        PlayEvent::InstallingLoader { loader, version } => {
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
        PlayEvent::MissingFiles(what) => eprintln!("{warn}: {what} is incomplete (offline)"),
        PlayEvent::ElyPatchMissing(path) => eprintln!(
            "{warn}: Ely.by is enabled but {} is missing",
            path.display()
        ),
        _ => {}
    }
}

/// An instance name as one shell word.
fn quoted(name: &str) -> String {
    if name
        .chars()
        .all(|c| c.is_alphanumeric() || "-_.".contains(c))
    {
        name.to_string()
    } else if cfg!(windows) {
        format!("\"{name}\"")
    } else {
        format!("'{}'", name.replace('\'', r"'\''"))
    }
}

mod signals {
    //! Ending by a signal without losing the time played: the game is stopped or
    //! waited for, then `rml play` exits with 128 plus the signal. The same signal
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

pub async fn handler(args: PlayArgs) {
    let instances = super::instance::instances();
    let mut options = PlayOptions::default();
    options.offline = args.offline;
    options.extras = args.extras.extras();
    let show_progress = std::io::stderr().is_terminal();
    let prepared = instances
        .prepare(&args.name, &options, |event| report(event, show_progress))
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));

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
    say!("{}: starting '{}'", Status::Task.for_stderr(), args.name);
    let (sender, mut stops) = mpsc::channel(4);
    let signal = signals::watch(sender);
    let result = launch_stoppable(
        &prepared,
        log,
        |output| match output {
            // A closed terminal must not stop the launcher while the game runs
            LaunchOutput::Line(line) if log.is_none() => {
                let _ = match line.stream {
                    GameStream::Stdout => writeln!(std::io::stdout(), "{}", line.text),
                    GameStream::Stderr => writeln!(std::io::stderr(), "{}", line.text),
                };
            }
            LaunchOutput::LogFailed { path, error } => say!(
                "{}: cannot write {}: {error}",
                Status::Warn.for_stderr(),
                path.display()
            ),
            LaunchOutput::WorldsRecovered(recovery) => super::world::report_recovery(recovery),
            LaunchOutput::WorldBackedUp(backup) => {
                say!(
                    "{}: world '{}' backed up as {}",
                    Status::Inf.for_stderr(),
                    backup.world,
                    backup.id
                );
                for path in &backup.skipped {
                    say!(
                        "{}: not in the backup (a link or special file): {}",
                        Status::Warn.for_stderr(),
                        path.display()
                    );
                }
            }
            _ => {}
        },
        &mut stops,
    )
    .await;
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
                quoted(&args.name)
            );
            std::process::exit(status.code().unwrap_or(1))
        }
        Ok(status) => say!(
            "{}: game process exited successfully: {status}",
            Status::Ok.for_stderr()
        ),
        Err(e @ InstanceError::WorldBackup(_)) => crate::cli::fail(format!(
            "{e}; the game was not started (turn the backup off with `rml instance edit {} --unset backup-worlds`)",
            quoted(&args.name)
        )),
        Err(e) => crate::cli::fail(e),
    }
}
