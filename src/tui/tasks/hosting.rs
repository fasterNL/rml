//! Your own servers. Their processes are asked over the network and may be
//! stuck, so each question has a thread of its own, which nothing waits for.

use std::io::{Read, Seek, SeekFrom};
use std::process::Stdio;
use std::time::Duration;

use rmlib::extra::server::{Server, ServerError, Servers};

use super::super::app::{
    ConsoleRead, HostAction, HostEffect, HostReply, HostRow, Outcome, Reply, Stamp,
};
use super::super::form::Invocation;
use super::super::process;
use super::super::text::{clean, clean_lines, sanitize};
use super::{Tasks, error, logs};

/// How many lines of what `rml server` printed are kept.
const PRINTED: usize = 40;

impl Tasks {
    /// The servers as configured now; in tests, those beside the instances.
    fn servers(&self) -> impl FnOnce() -> Outcome<Servers> + Send + 'static {
        let fixed = self
            .fixed
            .as_ref()
            .map(|i| i.root().with_file_name("servers"));
        move || match fixed {
            Some(root) => Ok(Servers::at(root)),
            None => Servers::load().map_err(error),
        }
    }

    fn ask<T: Send + 'static>(
        &self,
        wrap: impl FnOnce(Outcome<T>) -> HostReply + Send + 'static,
        work: impl FnOnce() -> Outcome<T> + Send + 'static,
    ) {
        let (done, answer) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            let _ = done.send(work());
        });
        let replies = self.replies.clone();
        tokio::spawn(async move {
            let answer = answer
                .await
                .unwrap_or_else(|_| Err("internal error".into()));
            let _ = replies.send(Reply::Host(wrap(answer)));
        });
    }

    pub(super) fn host(&mut self, effect: HostEffect) {
        match effect {
            // These change the interface only
            HostEffect::Join(_) => {}
            HostEffect::List => {
                let servers = self.servers();
                self.ask(HostReply::List, move || list(&servers()?));
            }
            HostEffect::Console(name, after, stamp) => {
                let (servers, of) = (self.servers(), name.clone());
                self.ask(
                    move |r| HostReply::Console(name, after, r),
                    move || console(&servers()?, &of, after, stamp),
                );
            }
            HostEffect::Send(name, command) => {
                let servers = self.servers();
                self.ask(HostReply::Sent, move || {
                    let client = servers()?.connect(&name).map_err(error)?;
                    client.send(&command).map(drop).map_err(error)
                });
            }
            HostEffect::Run(name, action) => {
                let replies = self.replies.clone();
                tokio::spawn(async move {
                    let done = run(&name, action).await;
                    let _ = replies.send(Reply::Host(HostReply::Done(name, action, done)));
                });
            }
            HostEffect::Delete(name) => {
                let servers = self.servers();
                self.job(move || {
                    servers()?.delete(&name).map_err(error)?;
                    Ok(format!("deleted {name}"))
                });
            }
            HostEffect::Log(name) => {
                let (servers, of) = (self.servers(), name.clone());
                self.ask(
                    move |r| HostReply::Log(name, r),
                    move || {
                        let file = servers()?.get(&of).map_err(error)?.console_log();
                        let tail = logs::read_tail(&file, None)?;
                        Ok(tail.map(|t| t.0).unwrap_or_default())
                    },
                );
            }
        }
    }
}

fn list(servers: &Servers) -> Outcome<Vec<HostRow>> {
    let names = servers.names().map_err(error)?;
    let rows = names.into_iter().map(|name| match row(servers, &name) {
        Ok(row) => row,
        Err(e) => HostRow {
            name,
            broken: Some(error(e)),
            ..HostRow::default()
        },
    });
    Ok(rows.collect())
}

fn row(servers: &Servers, name: &str) -> Result<HostRow, ServerError> {
    let server: Server = servers.get(name)?;
    let status = servers.status(name)?;
    let properties = server.properties()?;
    let config = &server.config;
    let shown = |text: &Option<String>| text.as_deref().map(sanitize);
    Ok(HostRow {
        name: server.name.clone(),
        version: sanitize(&status.version),
        state: status.state,
        players: status.players.iter().map(|p| sanitize(p)).collect(),
        address: sanitize(&status.address),
        port: status.port,
        exit: status.exit.as_deref().map(clean),
        eula: server.eula_accepted()?,
        open: properties.open_to_anyone(),
        ram: shown(&config.ram),
        java: config.java.as_ref().map(|j| sanitize(&j.to_string_lossy())),
        jvm_args: shown(&config.jvm_args),
        auto_restart: config.auto_restart,
        properties: properties
            .iter()
            .map(|(key, value)| (sanitize(key), sanitize(value)))
            .collect(),
        broken: None,
    })
}

fn console(
    servers: &Servers,
    name: &str,
    after: u64,
    stamp: Option<Stamp>,
) -> Outcome<ConsoleRead> {
    let file = || {
        let log = servers.get(name).map_err(error)?.console_log();
        Ok(ConsoleRead::File(logs::read_tail(&log, stamp)?))
    };
    let client = match servers.connect(name) {
        Ok(client) => client,
        Err(ServerError::NotRunning(_) | ServerError::Orphaned { .. }) => return file(),
        Err(e) => return Err(error(e)),
    };
    let (mut lines, mut next) = (Vec::new(), after);
    // One answer holds only so much
    for _ in 0..8 {
        let found = match client.lines(next, Duration::ZERO) {
            Ok(found) => found,
            Err(ServerError::NotRunning(_)) => return file(),
            Err(e) => return Err(error(e)),
        };
        next = found.next;
        if found.lines.is_empty() {
            break;
        }
        lines.extend(found.lines);
    }
    let lines = if lines.is_empty() {
        lines
    } else {
        clean_lines(&lines.join("\n"))
    };
    Ok(ConsoleRead::Live(lines, next))
}

/// Runs `rml server …` in a session of its own, which outlives the interface and
/// its terminal: what it starts must not be ended with us.
async fn run(name: &str, action: HostAction) -> Result<(), Vec<String>> {
    let failed = |e: std::io::Error| vec![format!("cannot run rml: {}", error(e))];
    let mut output = tempfile::tempfile().map_err(failed)?;
    let mut command = process::rml(&Invocation::new(action.args(name))).map_err(failed)?;
    command
        .stdin(Stdio::null())
        .stdout(output.try_clone().map_err(failed)?)
        .stderr(output.try_clone().map_err(failed)?);
    detach(&mut command);
    let status = command.status().await.map_err(failed)?;
    if status.success() {
        return Ok(());
    }
    let mut bytes = Vec::new();
    let read = output
        .seek(SeekFrom::Start(0))
        .and_then(|_| output.read_to_end(&mut bytes));
    read.map_err(failed)?;
    let lines = clean_lines(&String::from_utf8_lossy(&bytes));
    let skipped = lines.len().saturating_sub(PRINTED);
    Err(lines[skipped..].to_vec())
}

#[cfg(unix)]
fn detach(command: &mut tokio::process::Command) {
    // SAFETY: `setsid` may be called between fork and exec
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(windows)]
fn detach(command: &mut tokio::process::Command) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(not(any(unix, windows)))]
fn detach(_command: &mut tokio::process::Command) {}
