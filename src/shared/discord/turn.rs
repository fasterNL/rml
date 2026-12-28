//! One card out of several processes: an interface starts games as children, and a game
//! has the card while it runs.

use std::fs::{File, TryLockError};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Tells a child when the time in the card began.
const SINCE_VARIABLE: &str = "RML_DISCORD_SINCE";
/// Something older was not set by an interface that is still open.
const LONGEST: Duration = Duration::from_secs(30 * 24 * 3600);
const LOCK: &str = "discord.lock";

static INTERFACE: AtomicBool = AtomicBool::new(false);

/// Of this process, or of the interface that started it. The same for every state.
pub fn since() -> SystemTime {
    static SINCE: OnceLock<SystemTime> = OnceLock::new();
    *SINCE.get_or_init(|| handed_over().unwrap_or_else(SystemTime::now))
}

fn handed_over() -> Option<SystemTime> {
    read_since(&std::env::var(SINCE_VARIABLE).ok()?, SystemTime::now())
}

pub(super) fn read_since(text: &str, now: SystemTime) -> Option<SystemTime> {
    let since = UNIX_EPOCH.checked_add(Duration::from_secs(text.parse().ok()?))?;
    let age = now.duration_since(since).ok()?;
    (age <= LONGEST).then_some(since)
}

/// For a child `rml`.
#[cfg(any(feature = "tui", feature = "gui"))]
pub fn hand_over() -> Option<(&'static str, String)> {
    if !INTERFACE.load(Ordering::Relaxed) {
        return None;
    }
    let since = since().duration_since(UNIX_EPOCH).ok()?;
    Some((SINCE_VARIABLE, since.as_secs().to_string()))
}

pub(super) fn open_interface(open: bool) {
    INTERFACE.store(open, Ordering::Relaxed);
}

pub(super) fn interface_waits() -> bool {
    INTERFACE.load(Ordering::Relaxed) || handed_over().is_some()
}

/// Held by a game while the card is its own. The system frees it if the game crashes.
pub(super) struct Turn {
    _held: File,
}

fn path() -> PathBuf {
    musutils::fs::config::config_path("rml", LOCK)
}

impl Turn {
    pub fn take() -> Option<Self> {
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path());
        let file = file.ok()?;
        // Shared: several games can run
        file.try_lock_shared().ok()?;
        Some(Self { _held: file })
    }

    pub fn is_taken() -> bool {
        File::options()
            .write(true)
            .open(path())
            .is_ok_and(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
    }
}
