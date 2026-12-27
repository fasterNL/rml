//! What the terminal and the window interface have in common: nothing here draws.

// Each of them uses only a part of it
#![cfg_attr(not(all(feature = "tui", feature = "gui")), allow(dead_code))]

#[cfg(feature = "profiles")]
pub mod accounts;
#[cfg(all(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders",
    feature = "resman-worlds"
))]
pub mod adding;
pub mod command;
pub mod config;
#[cfg(feature = "instances")]
pub mod content;
#[cfg(any(feature = "tui", feature = "gui"))]
pub mod form;
#[cfg(feature = "server")]
pub mod hosting;
pub mod images;
#[cfg(any(feature = "tui", feature = "gui"))]
pub mod input;
pub mod library;
pub mod logs;
pub mod menu_entry;
#[cfg(feature = "modrinth")]
pub mod modrinth;
pub mod process;
#[cfg(unix)]
pub mod pty;
pub mod release;
pub mod setup;
#[cfg(any(feature = "tui", feature = "gui"))]
pub mod suggest;
#[cfg(any(feature = "tui", feature = "gui"))]
pub mod suggest_find;
pub mod tail;
pub mod text;
pub mod versions;

use std::path::Path;

use text::clean;

pub type Outcome<T> = Result<T, String>;

pub fn error(e: impl std::fmt::Display) -> String {
    clean(&e.to_string())
}

pub fn file_name(path: &Path) -> String {
    clean(&path.file_name().unwrap_or_default().to_string_lossy())
}

/// `seconds` since the epoch as `YYYY-MM-DD HH:MM` in UTC.
pub fn date(seconds: u64) -> String {
    crate::cli::commands::instance::snapshot::date(seconds)
}

pub fn date_of(time: std::time::SystemTime) -> String {
    let since = time.duration_since(std::time::UNIX_EPOCH);
    since.map_or_else(|_| "?".into(), |d| date(d.as_secs()))
}

/// Bytes for people.
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KiB", "MiB", "GiB", "TiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    let digits = usize::from(value < 10.0);
    format!("{value:.digits$} {}", UNITS[unit])
}

#[cfg(any(feature = "gui", feature = "resman-screenshots"))]
/// Hands a file or directory to the program of the system for it.
pub fn open(path: &Path) -> Outcome<()> {
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let failed = || clean(&format!("no viewer could open {}", path.display()));
    let mut command = crate::cli::opener::command(path);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // The viewer outlives the interface and gets none of its signals
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn().map_err(|_| failed())?;
    // A failure shows at once; some openers stay as long as the viewer does
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            _ => return Err(failed()),
        }
    }
    std::thread::spawn(move || child.wait());
    Ok(())
}
