//! Runs a command as a child `rml` and passes its output on.

#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
use tokio::io::AsyncWriteExt;
use tokio::sync::watch;

use super::super::app::Reply;
use super::super::form::Invocation;
#[cfg(unix)]
use super::super::process;
use super::super::process::Running;
use super::super::text::Cleaner;
use super::Tasks;
#[cfg(unix)]
use super::error;
#[cfg(unix)]
use crate::shared::command::asked;
use crate::shared::command::run;
#[cfg(unix)]
use crate::shared::pty::{self, Pty};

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
            let mut cleaner = Cleaner::default();
            let outcome = run(&invocation, stopped, |lines| {
                let lines = cleaner.clean(&lines);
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
