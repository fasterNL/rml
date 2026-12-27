//! What Discord shows: the states, their fields and the card made of them.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::super::input::Input;
use super::*;
use crate::shared::discord::{BUTTONS, Change, Draft, Field, Key, NONE, PICTURES, Settings, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// The whole activity, or one state.
    Switch(Option<State>),
    Key(Key),
    Line(State, Field),
    Picture(State, Field),
    Time(State),
    Text(State, Field),
    Opens(State, Field),
}

#[derive(Debug)]
pub struct Entry {
    pub cell: Cell,
    pub label: &'static str,
    /// Only of those that are typed.
    pub input: Input,
    pub error: Option<String>,
}

#[derive(Debug)]
pub struct DiscordView {
    pub draft: Draft,
    pub pages: Vec<Vec<Entry>>,
    pub page: usize,
    pub row: usize,
}

impl Cell {
    pub fn is_typed(self) -> bool {
        !matches!(
            self,
            Self::Switch(_)
                | Self::Time(_)
                | Self::Key(Key::HideAddress | Key::HideWorld | Key::HideNick)
        )
    }

    pub fn switched(self, settings: &Settings) -> Option<bool> {
        Some(match self {
            Self::Switch(None) => settings.enabled,
            Self::Switch(Some(state)) => !settings.is_off(state),
            Self::Time(state) => settings.look(state).time,
            Self::Key(Key::HideAddress) => settings.hide_address,
            Self::Key(Key::HideWorld) => settings.hide_world,
            Self::Key(Key::HideNick) => settings.hide_nick,
            _ => return None,
        })
    }

    fn typed(self, settings: &Settings) -> String {
        match self {
            Self::Line(state, field) => settings.look(state).line(field).to_string(),
            Self::Picture(state, field) => settings.look(state).picture(field).to_string(),
            Self::Text(state, field) => settings
                .look(state)
                .button(field)
                .and_then(|button| button.text.clone())
                .unwrap_or_default(),
            Self::Opens(state, field) => settings
                .look(state)
                .button(field)
                .map_or("none", |button| button.opens.name())
                .to_string(),
            Self::Key(key) => settings.key(key).to_string(),
            Self::Switch(_) | Self::Time(_) => String::new(),
        }
    }

    pub fn names(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Picture(..) => &PICTURES,
            Self::Opens(..) => &BUTTONS,
            _ => &[],
        }
    }

    fn default(self) -> Option<Change> {
        Some(match self {
            Self::Switch(_) => return None,
            Self::Key(key) => Change::Key(key, None),
            Self::Time(state) => Change::Field(state, Field::Time, None),
            Self::Line(state, field)
            | Self::Picture(state, field)
            | Self::Text(state, field)
            | Self::Opens(state, field) => Change::Field(state, field, None),
        })
    }
}

impl DiscordView {
    pub fn new(draft: Draft) -> Self {
        let entry = |cell: Cell, label| Entry {
            cell,
            label,
            input: cell.typed(draft.settings()).into(),
            error: None,
        };
        let of_state = |state| {
            use Field::{Button1, Button2, Large, Line1, Line2, Small};
            vec![
                entry(Cell::Switch(Some(state)), "Shown"),
                entry(Cell::Line(state, Line1), "First line"),
                entry(Cell::Line(state, Line2), "Second line"),
                entry(Cell::Picture(state, Large), "Large picture"),
                entry(Cell::Picture(state, Small), "Small picture"),
                entry(Cell::Time(state), "Time"),
                entry(Cell::Text(state, Button1), "Button 1 text"),
                entry(Cell::Opens(state, Button1), "Button 1 opens"),
                entry(Cell::Text(state, Button2), "Button 2 text"),
                entry(Cell::Opens(state, Button2), "Button 2 opens"),
            ]
        };
        let common = vec![
            entry(Cell::Switch(None), "Activity"),
            entry(Cell::Key(Key::HideAddress), "Hide the address"),
            entry(Cell::Key(Key::HideWorld), "Hide the world"),
            entry(Cell::Key(Key::HideNick), "Hide the nickname"),
            entry(Cell::Key(Key::Idle), "Away after minutes"),
        ];
        let mut pages = vec![common];
        pages.extend(State::ALL.map(of_state));
        Self {
            draft,
            pages,
            page: 0,
            row: 0,
        }
    }

    pub fn titles() -> Vec<&'static str> {
        let states = State::ALL.into_iter().map(State::name);
        std::iter::once("activity").chain(states).collect()
    }

    /// The first page shows a game.
    pub fn state(&self) -> State {
        let state = self.page.checked_sub(1).map(|at| State::ALL[at]);
        state.unwrap_or(State::Multiplayer)
    }

    pub fn current(&self) -> &Entry {
        &self.pages[self.page][self.row]
    }

    fn turn(&mut self, by: usize) {
        self.page = (self.page + by) % self.pages.len();
        self.row = self.row.min(self.pages[self.page].len() - 1);
    }

    fn take(&mut self) {
        let entries = &self.pages[self.page];
        let entry = &entries[self.row];
        let text = match (entry.cell, entry.input.text()) {
            (Cell::Line(..), text) if text.trim().is_empty() => NONE,
            (_, text) => text,
        };
        let made = match entry.cell {
            Cell::Key(key) => Change::key(key, text),
            Cell::Line(state, field) | Cell::Picture(state, field) => {
                Change::field(state, field, &[text])
            }
            Cell::Text(state, field) | Cell::Opens(state, field) => {
                let typed = |cell| {
                    let entry = entries.iter().find(|entry| entry.cell == cell);
                    entry.map_or("", |entry| entry.input.text())
                };
                let (text, opens) = (
                    typed(Cell::Text(state, field)),
                    typed(Cell::Opens(state, field)),
                );
                if text.is_empty() {
                    Change::field(state, field, &[opens])
                } else {
                    Change::field(state, field, &[text, opens])
                }
            }
            Cell::Switch(_) | Cell::Time(_) => return,
        };
        let error = match made {
            Ok(change) => {
                self.draft.make(change);
                None
            }
            Err(error) => Some(error),
        };
        // A button is two rows
        let field = entry.cell.default();
        for entry in &mut self.pages[self.page] {
            if entry.cell.default() == field {
                entry.error.clone_from(&error);
            }
        }
    }

    fn flip(&mut self) {
        let cell = self.current().cell;
        let Some(on) = cell.switched(self.draft.settings()) else {
            return;
        };
        let word = if on { "false" } else { "true" };
        let change = match cell {
            Cell::Switch(state) => Ok(Change::Switch(state, !on)),
            Cell::Time(state) => Change::field(state, Field::Time, &[word]),
            Cell::Key(key) => Change::key(key, word),
            _ => return,
        };
        if let Ok(change) = change {
            self.draft.make(change);
        }
    }

    fn put_default(&mut self) {
        let Some(change) = self.current().cell.default() else {
            return;
        };
        self.draft.make(change.clone());
        for entry in &mut self.pages[self.page] {
            if entry.cell.default().as_ref() == Some(&change) {
                entry.input = entry.cell.typed(self.draft.settings()).into();
                entry.error = None;
            }
        }
    }

    /// The next of the names; a link that is typed there is edited instead.
    fn choose(&mut self, back: bool) -> bool {
        let names = self.current().cell.names();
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
        self.pages[self.page][self.row].input = names[next].0.into();
        self.take();
        true
    }

    pub(super) fn paste(&mut self, text: &str) {
        if self.current().cell.is_typed() {
            self.pages[self.page][self.row].input.insert(text);
            self.take();
        }
    }

    fn find_error(&mut self) -> bool {
        for (page, entries) in self.pages.iter().enumerate() {
            if let Some(row) = entries.iter().position(|entry| entry.error.is_some()) {
                (self.page, self.row) = (page, row);
                return true;
            }
        }
        false
    }

    fn key(&mut self, key: KeyEvent) {
        let rows = self.pages[self.page].len();
        let typed = self.current().cell.is_typed();
        match key.code {
            KeyCode::Tab => self.turn(1),
            KeyCode::BackTab => self.turn(self.pages.len() - 1),
            KeyCode::Down => self.row = (self.row + 1) % rows,
            KeyCode::Up => self.row = (self.row + rows - 1) % rows,
            KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.put_default()
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if !typed => self.flip(),
            KeyCode::Left if self.choose(true) => {}
            KeyCode::Right if self.choose(false) => {}
            _ if typed && self.pages[self.page][self.row].input.key(key) => self.take(),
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
