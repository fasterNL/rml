//! Asks the terminal who it is and what pictures it can show.
//!
//! `TERM` does not tell: Kitty is often run as `xterm-256color`, and variables
//! are inherited by a terminal started from another one. The last question is
//! one that every terminal answers, so there is no waiting for the others.

/// What a terminal said about itself.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Answers {
    /// In lower case, with the version: `kitty(0.40.0)`.
    pub name: String,
    pub sixel: bool,
    /// Width and height of a character in pixels.
    pub cell: Option<(u16, u16)>,
}

/// Name and version, size of a character, and the kind of terminal.
#[cfg(unix)]
const QUESTIONS: &[u8] = b"\x1b[>q\x1b[16t\x1b[c";

/// Reads the answers; `None` until the last one is there.
#[cfg_attr(not(unix), allow(dead_code))]
pub fn parse(bytes: &[u8]) -> Option<Answers> {
    let text = String::from_utf8_lossy(bytes);
    let mut answers = Answers::default();
    if let Some((_, rest)) = text.split_once("\x1bP>|") {
        let end = rest.find(['\x1b', '\x07']).unwrap_or(rest.len());
        answers.name = rest[..end].to_lowercase();
    }
    let mut last = false;
    for part in text.split("\x1b[").skip(1) {
        let Some(end) = part.find(|c: char| c.is_ascii_alphabetic()) else {
            continue;
        };
        let values = &part[..end];
        match part.as_bytes()[end] {
            b't' => {
                let mut numbers = values.split(';').map(str::parse::<u16>);
                if let (Some(Ok(6)), Some(Ok(height)), Some(Ok(width))) =
                    (numbers.next(), numbers.next(), numbers.next())
                {
                    answers.cell = Some((width, height));
                }
            }
            b'c' if values.starts_with('?') => {
                answers.sixel = values[1..].split(';').skip(1).any(|v| v == "4");
                last = true;
            }
            _ => {}
        }
    }
    last.then_some(answers)
}

/// To be called before anything else reads the input. `None` without an answer.
#[cfg(unix)]
pub fn ask() -> Option<Answers> {
    use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};
    use std::io::Write;
    use std::time::{Duration, Instant};

    /// Enough for a slow connection. Only a terminal that never answers takes it.
    const PATIENCE: Duration = Duration::from_millis(1000);

    // Otherwise the answers would be shown, and held back until Enter
    enable_raw_mode().ok()?;
    let mut out = std::io::stdout();
    let sent = out.write_all(QUESTIONS).and_then(|()| out.flush());
    let until = Instant::now() + PATIENCE;
    let mut bytes = Vec::new();
    let mut answers = None;
    while sent.is_ok() && answers.is_none() && bytes.len() < 4096 {
        let left = until.saturating_duration_since(Instant::now());
        let mut input = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        let millis = i32::try_from(left.as_millis()).unwrap_or(0);
        // SAFETY: one valid entry, and a bounded wait
        let ready = unsafe { libc::poll(&mut input, 1, millis) };
        if ready <= 0 || input.revents & libc::POLLIN == 0 {
            break;
        }
        let mut chunk = [0u8; 256];
        // SAFETY: the buffer is valid for its length
        let read = unsafe { libc::read(0, chunk.as_mut_ptr().cast(), chunk.len()) };
        let Some(read) = usize::try_from(read).ok().filter(|n| *n > 0) else {
            break;
        };
        bytes.extend_from_slice(&chunk[..read]);
        answers = parse(&bytes);
    }
    let _ = disable_raw_mode();
    answers
}

#[cfg(not(unix))]
pub fn ask() -> Option<Answers> {
    None
}
