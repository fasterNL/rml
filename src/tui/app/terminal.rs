//! The terminal in which the game runs and logins ask their questions.

use std::num::NonZeroU16;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::form::Invocation;
use super::*;

/// How many rows can be scrolled back to.
const KEPT: usize = 10_000;

pub struct Terminal {
    pub title: String,
    pub parser: vt100::Parser,
    pub outcome: Option<Outcome<String>>,
    /// Tokens are hidden. Not in a login: its address has to be complete.
    pub mask: bool,
}

impl std::fmt::Debug for Terminal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Terminal({}, {:?})", self.title, self.outcome)
    }
}

impl Terminal {
    pub fn running(&self) -> bool {
        self.outcome.is_none()
    }

    fn scroll(&mut self, by: isize) {
        let screen = self.parser.screen_mut();
        let to = screen.scrollback().saturating_add_signed(by);
        screen.set_scrollback(to);
    }
}

/// What a terminal sends for a key.
fn encoded(key: KeyEvent, application: bool) -> Vec<u8> {
    let arrow = |end: char| {
        let start = if application { "\x1bO" } else { "\x1b[" };
        format!("{start}{end}").into_bytes()
    };
    let mut bytes = match key.code {
        KeyCode::Char(c) if key.modifiers.contains(KeyModifiers::CONTROL) => match c {
            '@'..='~' => vec![c as u8 & 0x1f],
            ' ' => vec![0],
            _ => Vec::new(),
        },
        KeyCode::Char(c) => c.to_string().into_bytes(),
        KeyCode::Enter => b"\r".to_vec(),
        KeyCode::Backspace => b"\x7f".to_vec(),
        KeyCode::Tab => b"\t".to_vec(),
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Up => arrow('A'),
        KeyCode::Down => arrow('B'),
        KeyCode::Right => arrow('C'),
        KeyCode::Left => arrow('D'),
        KeyCode::Home => arrow('H'),
        KeyCode::End => arrow('F'),
        KeyCode::Delete => b"\x1b[3~".to_vec(),
        _ => Vec::new(),
    };
    if key.modifiers.contains(KeyModifiers::ALT) && !bytes.is_empty() {
        bytes.insert(0, 0x1b);
    }
    bytes
}

impl App {
    /// Rows and columns of the terminal: the whole width, below its title.
    pub fn terminal_size(&self) -> (NonZeroU16, NonZeroU16) {
        let rows = self.size.1.saturating_sub(self.chrome() + 1);
        let at_least_one = |n| NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN);
        (at_least_one(rows), at_least_one(self.size.0))
    }

    /// Runs a command that asks something, or the game.
    pub(super) fn open_terminal(&mut self, invocation: Invocation, name: String) -> Vec<Effect> {
        if cfg!(not(unix)) {
            // The event loop gives it the whole screen
            return if self.free() {
                vec![Effect::Terminal(invocation, name)]
            } else {
                Vec::new()
            };
        }
        let title = invocation.shown.clone();
        let mask = invocation.args.first().is_some_and(|word| word == "run");
        let effects = self.start_job(name.clone(), Effect::Terminal(invocation, name));
        if !effects.is_empty() {
            let (rows, columns) = self.terminal_size();
            self.terminal = Some(Terminal {
                title,
                parser: vt100::Parser::new(rows, columns, KEPT),
                outcome: None,
                mask,
            });
            self.overlay = Overlay::Terminal;
        }
        effects
    }

    pub(super) fn in_terminal(&self) -> bool {
        self.terminal.as_ref().is_some_and(Terminal::running)
    }

    pub fn resized(&mut self, size: (u16, u16)) -> Vec<Effect> {
        self.size = size;
        let (rows, columns) = self.terminal_size();
        match &mut self.terminal {
            Some(terminal) => {
                terminal.parser.screen_mut().set_size(rows, columns);
                vec![Effect::Resize((rows.get(), columns.get()))]
            }
            None => Vec::new(),
        }
    }

    pub(super) fn terminal_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        let page = (self.page() as isize).max(1);
        let Some(terminal) = &mut self.terminal else {
            return Vec::new();
        };
        let running = terminal.running();
        self.overlay = Overlay::Terminal;
        match key.code {
            KeyCode::PageUp => terminal.scroll(page),
            KeyCode::PageDown => terminal.scroll(-page),
            KeyCode::Esc => {
                self.overlay = Overlay::None;
                if running {
                    self.info("it goes on in the background; ! shows it again");
                }
            }
            _ if running => {
                // Typing leads back to where the answer appears
                terminal.parser.screen_mut().set_scrollback(0);
                let application = terminal.parser.screen().application_cursor();
                let bytes = encoded(key, application);
                if !bytes.is_empty() {
                    return vec![Effect::Type(bytes)];
                }
            }
            KeyCode::Enter | KeyCode::Char('q') => self.overlay = Overlay::None,
            KeyCode::Up | KeyCode::Char('k') => terminal.scroll(1),
            KeyCode::Down | KeyCode::Char('j') => terminal.scroll(-1),
            KeyCode::Home | KeyCode::Char('g') => terminal.scroll(isize::MAX),
            KeyCode::End | KeyCode::Char('G') => terminal.parser.screen_mut().set_scrollback(0),
            _ => {}
        }
        Vec::new()
    }

    pub(super) fn terminal_paste(&mut self, text: &str) -> Vec<Effect> {
        let Some(terminal) = self.terminal.as_ref().filter(|t| t.running()) else {
            return Vec::new();
        };
        // An escape could end the paste and type the rest as keys
        let text: String = text.chars().filter(|c| *c != '\u{1b}').collect();
        let text = text.replace("\r\n", "\r").replace('\n', "\r");
        let text = if terminal.parser.screen().bracketed_paste() {
            format!("\x1b[200~{text}\x1b[201~")
        } else {
            text
        };
        vec![Effect::Type(text.into_bytes())]
    }

    /// Leaves, after a question if that ends a game.
    pub(super) fn quit(&mut self) -> Vec<Effect> {
        let Some(name) = self.job.clone().filter(|_| self.in_terminal()) else {
            return vec![Effect::Quit];
        };
        let lines = vec![format!("{name} is running. Stop it and leave?")];
        self.confirm("Leave", lines, Effect::Quit);
        Vec::new()
    }
}
