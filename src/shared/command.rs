//! Runs a command as a child `rml` and passes its output on.

use std::ffi::OsString;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::sync::watch;

use super::process;
#[cfg(unix)]
use super::pty::{self, Pty};
use super::text::{clean, sanitize};
use super::{Outcome, error};

/// A command ready to run as a child `rml`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Invocation {
    pub args: Vec<OsString>,
    /// The command line with secrets hidden.
    pub shown: String,
    pub env: Vec<(&'static str, String)>,
    /// A line for the standard input.
    pub stdin: Option<String>,
    /// It asks questions or draws on the terminal, so it gets the whole screen.
    pub terminal: bool,
}

/// Without what may be secret.
impl std::fmt::Debug for Invocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Invocation({})", self.shown)
    }
}

fn is_plain(word: &str) -> bool {
    let plain = |c: char| c.is_alphanumeric() || "-_=./:,@+%~•".contains(c);
    !word.is_empty() && word.chars().all(plain)
}

fn in_single_quotes(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// A word for a field of a form, which reads the same quotes on every system.
pub fn quoted(word: &str) -> String {
    if is_plain(word) {
        word.to_string()
    } else {
        in_single_quotes(word)
    }
}

/// A word of a command that is shown, as it is typed in a shell.
pub fn for_shell(word: &str) -> String {
    if is_plain(word) {
        word.to_string()
    } else {
        enclosed(word)
    }
}

/// In the quotes of a shell: `cmd` knows only double ones.
pub fn enclosed(word: &str) -> String {
    if !cfg!(windows) {
        return in_single_quotes(word);
    }
    // Backslashes before a quote count twice. After `\"` the rest would be outside for `cmd`
    let parts = word.split('"').map(|part| {
        let end = part.trim_end_matches('\\').len();
        format!("{part}{}", &part[end..])
    });
    format!("\"{}\"", parts.collect::<Vec<_>>().join("\"\""))
}

impl Invocation {
    /// A command without secrets, written by the interface itself.
    pub fn new<S: Into<OsString>>(args: impl IntoIterator<Item = S>) -> Self {
        let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
        let words: Vec<String> = args
            .iter()
            .map(|a| for_shell(&a.to_string_lossy()))
            .collect();
        let shown = format!("rml {}", words.join(" "));
        Self {
            shown: sanitize(&shown),
            args,
            ..Self::default()
        }
    }

    pub fn on_terminal(mut self) -> Self {
        self.terminal = true;
        self
    }
}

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

pub async fn asked(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|stop| *stop).await;
}

/// Runs a child `rml` until it ends or `stopped` turns true, and passes on the
/// lines it prints. They are as they came: to be made safe before they are shown.
pub async fn run(
    invocation: &Invocation,
    stopped: watch::Receiver<bool>,
    show: impl FnMut(Vec<String>),
) -> Outcome<String> {
    let command = process::rml(invocation).map_err(error)?;
    run_as(command, invocation, stopped, show).await
}

/// [`run`] with another program in the place of `rml`.
pub async fn run_as(
    mut command: tokio::process::Command,
    invocation: &Invocation,
    mut stopped: watch::Receiver<bool>,
    mut show: impl FnMut(Vec<String>),
) -> Outcome<String> {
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
    let mut flush = |end: bool| {
        split(end);
        let new = take(&lines);
        if !new.is_empty() {
            show(new);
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

#[cfg(test)]
#[test]
fn a_shown_word_is_one_in_the_shell() {
    let words = [
        "1.21",
        "",
        "my pack",
        r"C:\new packs\",
        r#"-Da="b c""#,
        r#"a\"b"#,
    ];
    let shown = words.map(for_shell).join(" ");
    if cfg!(windows) {
        let expected = r#"1.21 "" "my pack" "C:\new packs\\" "-Da=""b c""" "a\\""b""#;
        assert_eq!(shown, expected);
    } else {
        let expected = r#"1.21 '' 'my pack' 'C:\new packs\' '-Da="b c"' 'a\"b'"#;
        assert_eq!(shown, expected);
    }
    // A form reads the same everywhere
    let typed = words.map(quoted).join(" ");
    assert_eq!(rmlib::core::run::split_args(&typed).unwrap(), words);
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
