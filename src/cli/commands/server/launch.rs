//! Installing what a server needs and starting its background process.

use std::io::IsTerminal;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use musutils::types::Status;
use rmlib::core::config::path_overrides;
use rmlib::core::version::install::InstallEvent;
use rmlib::extra::server::{Server, ServerError, ServerEvent, ServerState, ServerStatus, Servers};

/// How long the background process may take to answer.
const ANSWER_TIME: Duration = Duration::from_secs(30);
/// A Java that cannot start at all has ended by then.
const SETTLE_TIME: Duration = Duration::from_secs(2);
const LAST_LINES: usize = 15;

pub async fn install(servers: &Servers, name: &str) -> Result<(), ServerError> {
    servers.install(name, progress()).await
}

/// Prints what is being downloaded.
pub fn progress() -> impl Fn(ServerEvent) + Send + Sync {
    let show_progress = std::io::stderr().is_terminal();
    let task = Status::Task.for_stderr();
    move |event| match event {
        ServerEvent::DownloadingServer { version, bytes } => {
            let size = bytes
                .map(|bytes| format!(" ({:.1} MiB)", bytes as f64 / 1_048_576.0))
                .unwrap_or_default();
            eprintln!(
                "{task}: downloading the server of Minecraft {}{size}",
                super::shown(&version)
            );
        }
        ServerEvent::ChosenBuild {
            core,
            build,
            stable,
        } => {
            eprintln!(
                "{task}: installing {}",
                super::core_text(core, Some(&build))
            );
            if !stable {
                super::warn(format!(
                    "{} is not a stable one",
                    super::core_text(core, Some(&build))
                ));
            }
        }
        ServerEvent::DownloadingLibraries { count } => {
            eprintln!("{task}: downloading {count} libraries")
        }
        ServerEvent::RunningInstaller { core } => eprintln!(
            "{task}: running the installer of {}, which may take some minutes",
            core.title()
        ),
        ServerEvent::InstallingJava { major } => eprintln!("{task}: installing Java {major}"),
        ServerEvent::Install(InstallEvent::Progress {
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
        _ => {}
    }
}

/// `rml server host NAME`, which outlives this process and its terminal.
fn spawn(server: &Server) -> std::io::Result<Child> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(["server", "host", "--", &server.name])
        .envs(crate::cli::path_env(path_overrides()))
        // Not a directory that somebody may want to unmount
        .current_dir(&server.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut command);
    command.spawn()
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: `setsid` may be called between fork and exec
    unsafe {
        command.pre_exec(|| {
            // A session of its own: no terminal, and no signals meant for ours
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(windows)]
fn detach(command: &mut Command) {
    use std::ffi::c_void;
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const HANDLE_FLAG_INHERIT: u32 = 1;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn SetHandleInformation(handle: *mut c_void, mask: u32, flags: u32) -> i32;
    }
    // Else it would hold our output open, and whoever reads that would wait for the
    // server to end. Standard input, output and error are -10, -11 and -12
    for which in [-10_i32, -11, -12] {
        // SAFETY: only a flag of our own handles changes; an invalid one is an error
        unsafe { SetHandleInformation(GetStdHandle(which as u32), HANDLE_FLAG_INHERIT, 0) };
    }
    // Without a console there is no window
    command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(not(any(unix, windows)))]
fn detach(_command: &mut Command) {}

/// Starts the background process and waits until it answers. `None` if the server
/// did not start: why is in its log.
fn start_host(servers: &Servers, server: &Server) -> std::io::Result<Option<ServerStatus>> {
    let mut host = spawn(server)?;
    let start = Instant::now();
    let mut answered = None;
    loop {
        let ended = host.try_wait()?.is_some();
        let status = servers
            .connect(&server.name)
            .and_then(|client| client.status());
        match status {
            Ok(status) if status.state == ServerState::Running => return Ok(Some(status)),
            Ok(status) if status.state == ServerState::Crashed => return Ok(None),
            Ok(status) if status.pid.is_some() || status.restarts > 0 => {
                let since = *answered.get_or_insert_with(Instant::now);
                if since.elapsed() >= SETTLE_TIME {
                    return Ok(Some(status));
                }
            }
            _ if ended || start.elapsed() >= ANSWER_TIME => return Ok(None),
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Installs what is missing, starts the server and says how it went.
pub async fn start(servers: &Servers, name: &str, accept_eula: bool) {
    let server = servers.get(name).unwrap_or_else(|e| super::fail(e));
    if accept_eula {
        server.accept_eula().unwrap_or_else(|e| super::fail(e));
    }
    servers.check_start(name).unwrap_or_else(|e| super::fail(e));
    install(servers, name)
        .await
        .unwrap_or_else(|e| super::fail(e));
    let backup = servers
        .backup_before_start(name)
        .unwrap_or_else(|e| super::fail(e));
    if let Some(backup) = backup {
        eprintln!(
            "{}: backed up the world as {}",
            Status::Inf.for_stderr(),
            backup.id
        );
    }
    super::warn_if_open(&server);
    let status = start_host(servers, &server).unwrap_or_else(|e| {
        crate::cli::fail(format!("cannot start the background process: {e}"));
    });
    let Some(status) = status else {
        let log = server.console_log();
        for line in last_lines(&server) {
            eprintln!("  {line}");
        }
        crate::cli::fail(format!(
            "server '{name}' did not start; its output is in {}",
            log.display()
        ));
    };
    let doing = if status.state == ServerState::Running {
        "runs"
    } else {
        "is starting"
    };
    println!(
        "{}: '{name}' {doing} at {}; see it with `rml server console {}`",
        Status::Ok.as_colored_str(),
        super::place(&status),
        super::word(name),
    );
}

fn last_lines(server: &Server) -> Vec<String> {
    let bytes = std::fs::read(server.console_log()).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    let skipped = lines.len().saturating_sub(LAST_LINES);
    lines[skipped..]
        .iter()
        .map(|line| super::shown(line))
        .collect()
}
