//! A line of text being edited.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Input {
    text: String,
    /// The cursor, in bytes; always on a character boundary.
    at: usize,
}

/// Never the text: it may be a password.
impl std::fmt::Debug for Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Input({} bytes)", self.text.len())
    }
}

impl<T: Into<String>> From<T> for Input {
    fn from(text: T) -> Self {
        let text = text.into();
        Self {
            at: text.len(),
            text,
        }
    }
}

impl Input {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The text before and after the cursor.
    pub fn parts(&self) -> (&str, &str) {
        self.text.split_at(self.at)
    }

    pub fn insert(&mut self, text: &str) {
        for c in text.chars().filter(|c| !c.is_control()) {
            self.text.insert(self.at, c);
            self.at += c.len_utf8();
        }
    }

    fn left(&self) -> usize {
        let before = self.text[..self.at].chars().next_back();
        self.at - before.map_or(0, char::len_utf8)
    }

    /// Whether the key was one of editing.
    pub fn key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('u') if ctrl => self.clear(),
            KeyCode::Char('w') if ctrl => {
                let kept = self.text[..self.at].trim_end();
                let start = kept.rfind(char::is_whitespace).map_or(0, |i| {
                    i + kept[i..].chars().next().map_or(1, char::len_utf8)
                });
                self.text.replace_range(start..self.at, "");
                self.at = start;
            }
            KeyCode::Char('a') if ctrl => self.at = 0,
            KeyCode::Char('e') if ctrl => self.at = self.text.len(),
            KeyCode::Char(c) if !ctrl && !key.modifiers.contains(KeyModifiers::ALT) => {
                self.insert(c.encode_utf8(&mut [0; 4]))
            }
            KeyCode::Backspace => {
                let to = self.left();
                self.text.replace_range(to..self.at, "");
                self.at = to;
            }
            KeyCode::Delete => {
                if self.at < self.text.len() {
                    self.text.remove(self.at);
                }
            }
            KeyCode::Left => self.at = self.left(),
            KeyCode::Right => {
                let next = self.text[self.at..].chars().next();
                self.at += next.map_or(0, char::len_utf8);
            }
            KeyCode::Home => self.at = 0,
            KeyCode::End => self.at = self.text.len(),
            _ => return false,
        }
        true
    }
}
