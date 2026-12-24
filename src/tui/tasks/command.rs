//! Runs a command as a child `rml` and passes its output on.

use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;

use super::super::app::{Outcome, Reply};
use super::super::form::Invocation;
use super::super::process::{self, Running};
use super::super::text::{Cleaner, clean};
use super::{Tasks, error};

/// Lines kept between two looks at them, and the longest one.
const PENDING: usize = 5000;
const LINE: usize = 64 * 1024;

type Lines = Arc<Mutex<Vec<String>>>;

fn take(lines: &Lines) -> Vec<String> {
    std::mem::take(&mut *lines.lock().unwrap_or_else(PoisonError::into_inner))
}

fn put(lines: &Lines, line: &[u8], cut: bool) {
    let mut text = String::from_utf8_lossy(line).into_owned();
    if cut {
        text.push('…');
    }
    let mut lines = lines.lock().unwrap_or_else(PoisonError::into_inner);
    lines.push(text);
    // The start is dropped: errors come last
    let extra = lines.len().saturating_sub(PENDING);
    lines.drain(..extra);
}

/// Reads lines to the end. What is longer than [`LINE`] is lost, not split: a
/// secret cut in two would not be recognised.
async fn read(mut from: impl AsyncRead + Unpin, lines: Lines) {
    let mut buffer = [0; 8192];
    let mut line = Vec::new();
    let mut cut = false;
    while let Ok(count) = from.read(&mut buffer).await {
        if count == 0 {
            break;
        }
        for &byte in &buffer[..count] {
            match byte {
                b'\n' => {
                    put(&lines, &line, cut);
                    line.clear();
                    cut = false;
                }
                _ if line.len() < LINE => line.push(byte),
                _ => cut = true,
            }
        }
    }
    if !line.is_empty() {
        put(&lines, &line, cut);
    }
}

impl Tasks {
    pub(super) fn exec(&mut self, invocation: Invocation) {
        let (stop, stopped) = watch::channel(false);
        self.stop = Some(stop);
        let replies = self.replies.clone();
        let running = Running::start();
        let work = tokio::spawn(async move {
            let _running = running;
            let mut last = String::new();
            let outcome = run(invocation, stopped, |lines| {
                if let Some(line) = lines.iter().rfind(|l| !l.trim().is_empty()) {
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

async fn run(
    invocation: Invocation,
    mut stopped: watch::Receiver<bool>,
    mut show: impl FnMut(Vec<String>),
) -> Outcome<String> {
    let mut command = process::rml(&invocation).map_err(error)?;
    command
        .stdin(if invocation.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|e| error(format!("cannot start rml: {e}")))?;
    if let (Some(mut input), Some(line)) = (child.stdin.take(), &invocation.stdin) {
        let _ = input.write_all(format!("{line}\n").as_bytes()).await;
    }
    let _background = process::Background::new(&child);
    let lines = Lines::default();
    let mut readers = tokio::task::JoinSet::new();
    if let Some(out) = child.stdout.take() {
        readers.spawn(read(out, Arc::clone(&lines)));
    }
    if let Some(err) = child.stderr.take() {
        readers.spawn(read(err, Arc::clone(&lines)));
    }
    let mut cleaner = Cleaner::default();
    let mut flush = || {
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
            _ = look.tick() => flush(),
        }
    };
    // Something the command left behind may keep the pipes open
    let rest = async { while readers.join_next().await.is_some() {} };
    let _ = tokio::time::timeout(Duration::from_millis(500), rest).await;
    flush();
    match status {
        None => Err("stopped".into()),
        Some(Ok(status)) if status.success() => Ok(format!("done: {}", clean(&invocation.shown))),
        Some(Ok(status)) => Err(status.to_string()),
        Some(Err(e)) => Err(error(e)),
    }
}
