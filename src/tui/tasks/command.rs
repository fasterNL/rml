//! Runs a command as a child `rml` and passes its output on.

use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::sync::watch;

use super::super::app::{Outcome, Reply};
use super::super::form::Invocation;
use super::super::process::{self, Running};
#[cfg(unix)]
use super::super::pty::{self, Pty};
use super::super::text::{Cleaner, Output, clean};
use super::{Tasks, error};

/// Lines kept between two looks at them, and the longest one.
const PENDING: usize = 5000;
const LINE: usize = 64 * 1024;

type Lines = Arc<Mutex<Vec<String>>>;

fn take(lines: &Lines) -> Vec<String> {
    std::mem::take(&mut *lines.lock().unwrap_or_else(PoisonError::into_inner))
}

fn put(lines: &Lines, line: &[u8], cut: bool) {
    let text = String::from_utf8_lossy(line);
    let mut text = text.trim_end_matches('\r').to_string();
    if cut {
        text.push('…');
    }
    let mut lines = lines.lock().unwrap_or_else(PoisonError::into_inner);
    lines.push(text);
    // The start is dropped: errors come last
    let extra = lines.len().saturating_sub(PENDING);
    lines.drain(..extra);
}

/// Splits output into lines. What is longer than [`LINE`] is lost, not split: a
/// secret cut in two would not be recognised.
#[derive(Default)]
struct Splitter {
    line: Vec<u8>,
    cut: bool,
    /// The last byte was a carriage return.
    returned: bool,
}

impl Splitter {
    fn feed(&mut self, bytes: &[u8], lines: &Lines) {
        for &byte in bytes {
            // Progress is written over itself: only the last state is a line
            if std::mem::replace(&mut self.returned, byte == b'\r')
                && !matches!(byte, b'\n' | b'\r')
            {
                self.line.clear();
                self.cut = false;
            }
            match byte {
                b'\n' => {
                    put(lines, &self.line, self.cut);
                    self.line.clear();
                    self.cut = false;
                }
                _ if self.line.len() < LINE => self.line.push(byte),
                _ => self.cut = true,
            }
        }
    }

    fn end(&mut self, lines: &Lines) {
        if !self.line.is_empty() {
            put(lines, &self.line, self.cut);
            self.line.clear();
        }
    }
}

#[cfg(not(unix))]
async fn read(mut from: impl tokio::io::AsyncRead + Unpin, lines: Lines) {
    use tokio::io::AsyncReadExt;
    let mut buffer = [0; 8192];
    let mut splitter = Splitter::default();
    while let Ok(count @ 1..) = from.read(&mut buffer).await {
        splitter.feed(&buffer[..count], &lines);
    }
    splitter.end(&lines);
}

/// What the event loop asks of a program in a terminal.
#[cfg(unix)]
pub struct Interactive {
    typed: std::sync::mpsc::Sender<Vec<u8>>,
    master: std::fs::File,
}

#[cfg(unix)]
impl Interactive {
    pub fn send(&self, bytes: Vec<u8>) {
        let _ = self.typed.send(bytes);
    }

    pub fn resize(&self, size: (u16, u16)) {
        pty::resize(&self.master, size);
    }
}

#[cfg(test)]
#[test]
fn progress_is_one_line() {
    let lines = Lines::default();
    let mut splitter = Splitter::default();
    for part in 0..LINE {
        splitter.feed(format!("\r{part}%").as_bytes(), &lines);
    }
    splitter.feed(b"\rdone\r\nnext\r", &lines);
    splitter.feed(b"\nlast", &lines);
    splitter.end(&lines);
    let lines = lines.lock().unwrap();
    assert_eq!(lines.iter().collect::<Vec<_>>(), ["done", "next", "last"]);
}

impl Tasks {
    /// Runs a command in a terminal of its own, `size` rows and columns large.
    #[cfg(unix)]
    pub fn terminal(&mut self, invocation: Invocation, name: String, size: (u16, u16)) {
        let started = (|| {
            let command = process::rml(&invocation)?;
            let pty = Pty::open(size)?;
            let child = pty.spawn(command, invocation.stdin.is_some())?;
            let master = pty.into_master();
            let interactive = Interactive {
                typed: pty::writer(master.try_clone()?),
                master: master.try_clone()?,
            };
            Ok::<_, std::io::Error>((child, master, interactive))
        })();
        let (child, master, interactive) = match started {
            Ok(started) => started,
            Err(e) => {
                let text = error(format!("cannot start rml: {e}"));
                let _ = self.replies.send(Reply::Returned(Err(text)));
                return;
            }
        };
        let (stop, stopped) = watch::channel(false);
        self.stop = Some(stop);
        self.interactive = Some(interactive);
        let replies = self.replies.clone();
        let work = tokio::spawn(async move {
            let status = attend(child, master, &invocation, stopped, |bytes| {
                let _ = replies.send(Reply::Printed(bytes));
            })
            .await;
            Reply::Returned(match status {
                Ok(status) if status.success() => Ok(format!("{name} exited")),
                // 128 + SIGINT: stopped with Ctrl+C
                Ok(status)
                    if status.code() == Some(130)
                        || std::os::unix::process::ExitStatusExt::signal(&status)
                            == Some(libc::SIGINT) =>
                {
                    Ok(format!("{name} stopped"))
                }
                Ok(status) if invocation.args.first().is_some_and(|a| a == "run") => {
                    Err(format!("{name}: {status}; see the logs (6), c"))
                }
                Ok(status) => Err(format!("{name}: {status}")),
                Err(e) => Err(error(e)),
            })
        });
        self.job = Some(self.send(work, |e| Reply::Returned(Err(e))));
    }

    pub(super) fn exec(&mut self, invocation: Invocation) {
        let (stop, stopped) = watch::channel(false);
        self.stop = Some(stop);
        let replies = self.replies.clone();
        let running = Running::start();
        let work = tokio::spawn(async move {
            let _running = running;
            let mut last = String::new();
            let outcome = run(invocation, stopped, |lines| {
                if let Some(line) = lines
                    .iter()
                    .map(|l| &l.text)
                    .rfind(|l| !l.trim().is_empty())
                {
                    last = line.trim().to_string();
                }
                let _ = replies.send(Reply::Output(lines));
            })
            .await;
            Reply::Exited(match outcome {
                Err(e) if !last.is_empty() => Err(format!("{e}: {last}")),
                other => other,
            })
        });
        self.job = Some(self.send(work, |e| Reply::Exited(Err(e))));
    }
}

async fn asked(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|stop| *stop).await;
}

/// Passes on what a program in a terminal prints until it ends.
#[cfg(unix)]
async fn attend(
    mut child: tokio::process::Child,
    master: std::fs::File,
    invocation: &Invocation,
    mut stopped: watch::Receiver<bool>,
    show: impl Fn(Vec<u8>),
) -> std::io::Result<std::process::ExitStatus> {
    let _background = process::Background::new(&child);
    if let (Some(mut input), Some(line)) = (child.stdin.take(), &invocation.stdin) {
        let _ = input.write_all(format!("{line}\n").as_bytes()).await;
    }
    let printed = pty::Printed::default();
    let ended = pty::read(master, printed.clone());
    let flush = || Some(printed.take()).filter(|p| !p.is_empty()).map(&show);
    let mut look = tokio::time::interval(Duration::from_millis(30));
    let status = loop {
        tokio::select! {
            status = child.wait() => break status,
            () = asked(&mut stopped) => {
                process::terminate(&mut child).await;
                break child.wait().await;
            }
            _ = look.tick() => {
                flush();
            }
        }
    };
    // Something the program left behind may keep the terminal open
    let _ = tokio::time::timeout(Duration::from_millis(300), ended).await;
    flush();
    status
}

async fn run(
    invocation: Invocation,
    mut stopped: watch::Receiver<bool>,
    mut show: impl FnMut(Vec<Output>),
) -> Outcome<String> {
    let mut command = process::rml(&invocation).map_err(error)?;
    command.stdin(if invocation.stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    // To a terminal it writes in colour, and in the order it happens
    #[cfg(unix)]
    let terminal = {
        let terminal = Pty::open((50, 200)).map_err(error)?;
        command
            .stdout(terminal.output().map_err(error)?)
            .stderr(terminal.output().map_err(error)?);
        terminal
    };
    #[cfg(not(unix))]
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|e| error(format!("cannot start rml: {e}")))?;
    // It holds the other end of the output
    drop(command);
    if let (Some(mut input), Some(line)) = (child.stdin.take(), &invocation.stdin) {
        let _ = input.write_all(format!("{line}\n").as_bytes()).await;
    }
    let _background = process::Background::new(&child);
    let lines = Lines::default();
    #[cfg(unix)]
    let (printed, splitter) = (pty::Printed::default(), Mutex::new(Splitter::default()));
    #[cfg(unix)]
    let ended = pty::read(terminal.into_master(), printed.clone());
    #[cfg(unix)]
    let split = |end: bool| {
        let mut splitter = splitter.lock().unwrap_or_else(PoisonError::into_inner);
        splitter.feed(&printed.take(), &lines);
        if end {
            splitter.end(&lines);
        }
    };
    #[cfg(not(unix))]
    let split = |_: bool| {};
    #[cfg(not(unix))]
    let ended = {
        let mut readers = tokio::task::JoinSet::new();
        if let Some(out) = child.stdout.take() {
            readers.spawn(read(out, Arc::clone(&lines)));
        }
        if let Some(err) = child.stderr.take() {
            readers.spawn(read(err, Arc::clone(&lines)));
        }
        async move { while readers.join_next().await.is_some() {} }
    };
    let mut cleaner = Cleaner::default();
    let mut flush = |end: bool| {
        split(end);
        let new = take(&lines);
        if !new.is_empty() {
            show(cleaner.clean(&new));
        }
    };
    let mut look = tokio::time::interval(Duration::from_millis(60));
    let status = loop {
        tokio::select! {
            status = child.wait() => break Some(status),
            () = asked(&mut stopped) => {
                process::terminate(&mut child).await;
                break None;
            }
            _ = look.tick() => flush(false),
        }
    };
    // Something the command left behind may keep the output open
    let _ = tokio::time::timeout(Duration::from_millis(500), ended).await;
    flush(true);
    match status {
        None => Err("stopped".into()),
        Some(Ok(status)) if status.success() => Ok(format!("done: {}", clean(&invocation.shown))),
        Some(Ok(status)) => Err(status.to_string()),
        Some(Err(e)) => Err(error(e)),
    }
}
