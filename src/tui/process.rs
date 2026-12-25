//! Noticing that the terminal is gone.

#[cfg(unix)]
use std::sync::atomic::Ordering;
#[cfg(unix)]
use std::time::Duration;

pub use crate::shared::process::*;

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
        let mut last = (beats(), Instant::now());
        loop {
            std::thread::sleep(Duration::from_millis(50));
            let now = beats();
            if now != last.0 {
                last = (now, Instant::now());
            }
            let changing = changing() && gone.elapsed() < Duration::from_secs(2);
            let stuck = last.1.elapsed() > Duration::from_millis(500) && !changing;
            if stuck || gone.elapsed() > Duration::from_secs(15) {
                end_background();
                std::process::exit(128 + libc::SIGHUP);
            }
        }
    });
}
