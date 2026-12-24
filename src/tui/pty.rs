//! A terminal for a child process, so that it keeps its colours and can ask
//! questions while the interface stays.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Duration;

use tokio::process::{Child, Command};

/// Output waits in the kernel, and the child with it, once this much is unread.
const PENDING: usize = 1024 * 1024;

pub struct Pty {
    master: OwnedFd,
    slave: OwnedFd,
}

fn window((rows, columns): (u16, u16)) -> libc::winsize {
    libc::winsize {
        ws_row: rows,
        ws_col: columns,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

impl Pty {
    pub fn open(size: (u16, u16)) -> std::io::Result<Self> {
        let (mut master, mut slave) = (-1, -1);
        let size = window(size);
        // SAFETY: two valid places for descriptors and a valid size; no name or
        // settings are asked for
        let made = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null(),
                &size,
            )
        };
        if made != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: both were just opened and belong to nobody else
        let pty = unsafe {
            Self {
                master: OwnedFd::from_raw_fd(master),
                slave: OwnedFd::from_raw_fd(slave),
            }
        };
        for fd in [&pty.master, &pty.slave] {
            // SAFETY: an open descriptor. A child that kept the master would
            // never see its terminal close
            if unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) } != 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok(pty)
    }

    pub fn output(&self) -> std::io::Result<Stdio> {
        Ok(self.slave.try_clone()?.into())
    }

    /// Starts the command with this as its terminal. Its input is the terminal
    /// too unless `piped`.
    pub fn spawn(&self, mut command: Command, piped: bool) -> std::io::Result<Child> {
        command
            .stdin(if piped {
                Stdio::piped()
            } else {
                self.output()?
            })
            .stdout(self.output()?)
            .stderr(self.output()?)
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor");
        // SAFETY: only system calls that are allowed after a fork
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(1, libc::TIOCSCTTY as _, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        command.spawn()
    }

    /// Our end, once the child has its own: it ends when the child does.
    pub fn into_master(self) -> File {
        self.master.into()
    }
}

pub fn resize(master: &File, size: (u16, u16)) {
    let size = window(size);
    // SAFETY: an open descriptor and a valid size
    unsafe { libc::ioctl(master.as_raw_fd(), libc::TIOCSWINSZ as _, &size) };
}

/// What a terminal printed and nobody took yet.
#[derive(Clone, Default)]
pub struct Printed(Arc<Mutex<Vec<u8>>>);

impl Printed {
    pub fn take(&self) -> Vec<u8> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Adds these bytes; whether there is room for more.
    fn put(&self, bytes: &[u8]) -> bool {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.extend_from_slice(bytes);
        all.len() < PENDING
    }
}

/// Reads to the end on a thread of its own, which nothing has to wait for.
/// The receiver is told when it is over.
pub fn read(mut master: File, printed: Printed) -> tokio::sync::oneshot::Receiver<()> {
    let (over, ended) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let mut buffer = [0; 8192];
        // Without anybody on the other side it is an error, not an end
        while let Ok(count @ 1..) = master.read(&mut buffer) {
            let mut room = printed.put(&buffer[..count]);
            while !room {
                std::thread::sleep(Duration::from_millis(5));
                room = printed.put(&[]);
            }
        }
        let _ = over.send(());
    });
    ended
}

/// Writes on a thread of its own: a child that does not read would block us.
pub fn writer(mut master: File) -> mpsc::Sender<Vec<u8>> {
    let (sender, typed) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        for bytes in typed {
            if master.write_all(&bytes).is_err() {
                break;
            }
        }
    });
    sender
}
