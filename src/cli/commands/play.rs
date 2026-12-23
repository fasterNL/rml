use std::io::{IsTerminal, Write};
use std::path::PathBuf;

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::core::run::{GameStream, build_command_with};
use rmlib::core::version::install::InstallEvent;
use rmlib::extra::instances::{InstanceError, LaunchOutput, PlayEvent, PlayOptions, launch};

use super::launch_args::LaunchExtraArgs;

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
    eprintln!(
        "{}: game log: {}",
        Status::Inf.for_stderr(),
        log.unwrap_or(&prepared.latest_log).display()
    );
    eprintln!("{}: starting '{}'", Status::Task.for_stderr(), args.name);
    let result = launch(&prepared, log, |output| match output {
        // A closed terminal must not stop the launcher while the game runs
        LaunchOutput::Line(line) if log.is_none() => {
            let _ = match line.stream {
                GameStream::Stdout => writeln!(std::io::stdout(), "{}", line.text),
                GameStream::Stderr => writeln!(std::io::stderr(), "{}", line.text),
            };
        }
        LaunchOutput::LogFailed { path, error } => eprintln!(
            "{}: cannot write {}: {error}",
            Status::Warn.for_stderr(),
            path.display()
        ),
        LaunchOutput::WorldsRecovered(recovery) => super::world::report_recovery(recovery),
        LaunchOutput::WorldBackedUp(backup) => {
            eprintln!(
                "{}: world '{}' backed up as {}",
                Status::Inf.for_stderr(),
                backup.world,
                backup.id
            );
            for path in &backup.skipped {
                eprintln!(
                    "{}: not in the backup (a link or special file): {}",
                    Status::Warn.for_stderr(),
                    path.display()
                );
            }
        }
        _ => {}
    })
    .await;
    match result {
        Ok(status) if !status.success() => {
            // A status prints as "exit status: 3": not to be introduced twice
            let how = match status.code() {
                Some(code) => format!("status: {code}"),
                None => status.to_string(),
            };
            eprintln!(
                "{}: game process exited with {how}",
                Status::Err.for_stderr()
            );
            eprintln!(
                "{}: to find the cause run: rml crash {}",
                Status::Inf.for_stderr(),
                quoted(&args.name)
            );
            std::process::exit(status.code().unwrap_or(1))
        }
        Ok(status) => eprintln!(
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
