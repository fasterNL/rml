//! Starting a child `rml`, noticing that the terminal is gone, and ending a game.

use std::sync::atomic::{AtomicI32, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use rmlib::core::config::path_overrides;

use super::args::path_env;
use super::form::Invocation;

/// Advanced by every loop of the main thread; see [`watch_terminal`].
static BEAT: AtomicU64 = AtomicU64::new(0);
/// Changes being made.
static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// The command that runs in the background, or 0.
static COMMAND: AtomicI32 = AtomicI32::new(0);

/// Held while a background command runs, so that it never outlives us.
pub struct Background;

impl Background {
    pub fn new(child: &tokio::process::Child) -> Self {
        let pid = child.id().and_then(|pid| i32::try_from(pid).ok());
        COMMAND.store(pid.unwrap_or(0), Ordering::SeqCst);
        Self
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        COMMAND.store(0, Ordering::SeqCst);
    }
}

/// Ends it without the main thread, which may be stuck.
#[cfg(unix)]
fn end_background() {
    let pid = COMMAND.load(Ordering::SeqCst);
    if pid == 0 {
        return;
    }
    let mut all = descendants(pid);
    all.push(pid);
    for kind in [libc::SIGTERM, libc::SIGKILL] {
        for &pid in &all {
            signal(pid, kind);
        }
        std::thread::sleep(Duration::from_millis(300));
        all.retain(|&pid| signal(pid, 0));
    }
}

/// A child `rml` with the directories of this one.
pub fn rml(invocation: &Invocation) -> std::io::Result<tokio::process::Command> {
    let mut command = tokio::process::Command::new(std::env::current_exe()?);
    command
        .args(&invocation.args)
        .env(crate::cli::commands::versions::install::TUI_PROGRESS, "1")
        .envs(path_env(path_overrides()))
        .envs(invocation.env.iter().map(|(name, value)| (name, value)));
    Ok(command)
}

pub fn beat() {
    BEAT.fetch_add(1, Ordering::Relaxed);
}

/// Held while a change is being made.
pub struct Running;

impl Running {
    pub fn start() -> Self {
        RUNNING.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Whether the terminal of the input or the output was closed.
#[cfg(unix)]
pub fn hung_up() -> bool {
    let mut fds = [0, 1].map(|fd| libc::pollfd {
        fd,
        events: 0,
        revents: 0,
    });
    // SAFETY: a valid array of this length, and no waiting
    let ready = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, 0) };
    ready > 0
        && fds
            .iter()
            .any(|fd| fd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0)
}

#[cfg(not(unix))]
pub fn hung_up() -> bool {
    false
}

/// Ends the process when the terminal is closed and the main thread cannot.
///
/// Waiting for input does not return on a closed terminal (crossterm reads the
/// end of file again and again), and without a controlling terminal no `SIGHUP`
/// arrives either. So another thread looks: it asks the main one to leave, and
/// if that one no longer goes round, leaves itself.
#[cfg(unix)]
pub fn watch_terminal(stop: std::sync::Arc<std::sync::atomic::AtomicI32>) {
    use std::time::Instant;
    std::thread::spawn(move || {
        while !hung_up() {
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = stop.compare_exchange(0, libc::SIGHUP, Ordering::SeqCst, Ordering::SeqCst);
        let gone = Instant::now();
        let mut last = (BEAT.load(Ordering::Relaxed), Instant::now());
        loop {
            std::thread::sleep(Duration::from_millis(50));
            let now = BEAT.load(Ordering::Relaxed);
            if now != last.0 {
                last = (now, Instant::now());
            }
            let changing =
                RUNNING.load(Ordering::SeqCst) > 0 && gone.elapsed() < Duration::from_secs(2);
            let stuck = last.1.elapsed() > Duration::from_millis(500) && !changing;
            if stuck || gone.elapsed() > Duration::from_secs(15) {
                end_background();
                std::process::exit(128 + libc::SIGHUP);
            }
        }
    });
}

/// The processes started by `pid`, found through `/proc`.
#[cfg(target_os = "linux")]
fn descendants(pid: i32) -> Vec<i32> {
    let parents: Vec<(i32, i32)> = std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let child = entry.file_name().to_str()?.parse().ok()?;
            // A server of one's own goes on without us, and so does its Java
            let line = std::fs::read(entry.path().join("cmdline")).unwrap_or_default();
            if line
                .split(|&b| b == 0)
                .skip(1)
                .take(2)
                .eq([&b"server"[..], b"host"])
            {
                return None;
            }
            // `pid (name) state ppid ...`, and the name may hold spaces and brackets
            let stat = std::fs::read_to_string(entry.path().join("stat")).ok()?;
            let rest = &stat[stat.rfind(')')? + 1..];
            Some((child, rest.split_whitespace().nth(1)?.parse().ok()?))
        })
        .collect();
    let mut found = vec![pid];
    let mut next = 0;
    while next < found.len() {
        let parent = found[next];
        next += 1;
        found.extend(parents.iter().filter(|p| p.1 == parent).map(|p| p.0));
    }
    found.split_off(1)
}

#[cfg(all(unix, not(target_os = "linux")))]
fn descendants(_pid: i32) -> Vec<i32> {
    Vec::new()
}

#[cfg(unix)]
fn signal(pid: i32, signal: i32) -> bool {
    // SAFETY: no memory is involved; `pid` is one process, never a group
    pid > 1 && unsafe { libc::kill(pid, signal) == 0 }
}

/// Whether `child` and the `others` are gone within `limit`.
#[cfg(unix)]
async fn gone(child: &mut tokio::process::Child, others: &[i32], limit: Duration) -> bool {
    let until = tokio::time::Instant::now() + limit;
    loop {
        beat();
        let done = !matches!(child.try_wait(), Ok(None));
        if done && !others.iter().any(|&pid| signal(pid, 0)) {
            return true;
        }
        if tokio::time::Instant::now() >= until {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}

/// Ends the `rml run` that runs the game. It is asked, and then ends the game
/// itself and records the time played. Asked again it kills the game; what still
/// does not end is killed here.
#[cfg(unix)]
pub async fn terminate(child: &mut tokio::process::Child) {
    let Some(launcher) = child.id().and_then(|pid| i32::try_from(pid).ok()) else {
        return;
    };
    // While installing it dies at once and leaves the installer behind
    let mut others = descendants(launcher);
    signal(launcher, libc::SIGTERM);
    if !gone(child, &[], Duration::from_secs(5)).await {
        others.extend(descendants(launcher));
        signal(launcher, libc::SIGTERM);
        if !gone(child, &[], Duration::from_secs(2)).await {
            others.extend(descendants(launcher));
            let _ = child.start_kill();
        }
    }
    for &pid in &others {
        signal(pid, libc::SIGTERM);
    }
    if !gone(child, &others, Duration::from_secs(1)).await {
        for &pid in &others {
            signal(pid, libc::SIGKILL);
        }
        gone(child, &others, Duration::from_secs(1)).await;
    }
}

#[cfg(not(unix))]
pub async fn terminate(child: &mut tokio::process::Child) {
    let _ = child.start_kill();
    let _ = tokio::time::timeout(Duration::from_secs(1), child.wait()).await;
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::process::{Command, Stdio};

    #[test]
    fn the_background_process_of_a_server_is_not_ended_with_us() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("server"), "read line\n").unwrap();
        // Waiting for a line, with the words of `rml server …`
        let spawn = |word| {
            let mut command = Command::new("sh");
            command.args(["server", word]).current_dir(dir.path());
            command.stdin(Stdio::piped()).spawn().unwrap()
        };
        let (mut host, mut other) = (spawn("host"), spawn("start"));
        let found = super::descendants(std::process::id() as i32);
        let has = |child: &std::process::Child| found.contains(&(child.id() as i32));
        let seen = (has(&host), has(&other));
        for child in [&mut host, &mut other] {
            let _ = child.kill();
            let _ = child.wait();
        }
        assert_eq!(seen, (false, true));
    }
}
