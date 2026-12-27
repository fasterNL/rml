//! The keys of the settings of the Discord activity.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;
pub use crate::shared::discord::{Cell, Entry, Form as DiscordView};

impl DiscordView {
    fn turn(&mut self, by: usize) {
        self.page = (self.page + by) % self.pages.len();
        self.row = self.row.min(self.pages[self.page].len() - 1);
    }

    /// The next of the names; a link that is typed there is edited instead.
    fn choose(&mut self, back: bool) -> bool {
        let cell = self.current().cell;
        let names = cell.names();
        let text = self.current().input.text();
        if names.is_empty() || text.contains(':') {
            return false;
        }
        let at = names.iter().position(|(name, _)| *name == text);
        let next = match (at, back) {
            (Some(at), false) => (at + 1) % names.len(),
            (Some(at), true) => (at + names.len() - 1) % names.len(),
            (None, _) => 0,
        };
        self.set(cell, names[next].0.into());
        true
    }

    pub(super) fn paste(&mut self, text: &str) {
        let cell = self.current().cell;
        if cell.is_typed() {
            self.pages[self.page][self.row].input.insert(text);
            self.take(cell);
        }
    }

    fn key(&mut self, key: KeyEvent) {
        let rows = self.pages[self.page].len();
        let cell = self.current().cell;
        let typed = cell.is_typed();
        match key.code {
            KeyCode::Tab => self.turn(1),
            KeyCode::BackTab => self.turn(self.pages.len() - 1),
            KeyCode::Down => self.row = (self.row + 1) % rows,
            KeyCode::Up => self.row = (self.row + rows - 1) % rows,
            KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.put_default(cell)
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if !typed => self.flip(cell),
            KeyCode::Left if self.choose(true) => {}
            KeyCode::Right if self.choose(false) => {}
            _ if typed && self.pages[self.page][self.row].input.key(key) => self.take(cell),
            _ => {}
        }
    }
}

impl App {
    pub(super) fn discord_key(&mut self, mut view: Box<DiscordView>, key: KeyEvent) -> Vec<Effect> {
        match key.code {
            KeyCode::Esc => {
                self.info(if view.draft.is_changed() {
                    "nothing was changed"
                } else {
                    ""
                });
                return Vec::new();
            }
            KeyCode::Enter if view.find_error() => {}
            KeyCode::Enter if !view.draft.is_changed() => {
                self.info("nothing was changed");
                return Vec::new();
            }
            KeyCode::Enter if self.free() => {
                let save = Effect::SaveDiscord(Box::new(view.draft));
                return self.start_job("saving the Discord activity", save);
            }
            KeyCode::Enter => {}
            _ => view.key(key),
        }
        self.overlay = Overlay::Discord(view);
        Vec::new()
    }
}
