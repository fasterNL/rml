//! The settings as an interface shows them: their entries, what is typed there and what
//! is wrong with it.

use super::super::input::Input;
use super::Draft;
use super::settings::{BUTTONS, Change, Field, Key, NONE, PICTURES, Settings, State};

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

#[derive(Clone, Debug)]
pub struct Entry {
    pub cell: Cell,
    pub label: &'static str,
    /// Only of those that are typed.
    pub input: Input,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Form {
    pub draft: Draft,
    pub pages: Vec<Vec<Entry>>,
    pub page: usize,
    pub row: usize,
}

impl Cell {
    pub fn is_typed(self) -> bool {
        match self {
            Self::Switch(_) | Self::Time(_) => false,
            Self::Key(key) => key.parse("true").is_err(),
            _ => true,
        }
    }

    pub fn switched(self, settings: &Settings) -> Option<bool> {
        Some(match self {
            Self::Switch(None) => settings.enabled,
            Self::Switch(Some(state)) => !settings.is_off(state),
            Self::Time(state) => settings.look(state).time,
            Self::Key(key) => return settings.key(key).as_bool(),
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
                .map_or(NONE, |button| button.opens.name())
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

    /// The change that puts its default back.
    pub fn default(self) -> Option<Change> {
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

fn label(key: Key) -> &'static str {
    match key.name() {
        "hide-address" => "Hide the address",
        "hide-world" => "Hide the world",
        "hide-nick" => "Hide the nickname",
        "idle" => "Away after minutes",
        other => other,
    }
}

impl Form {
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
        let mut common = vec![entry(Cell::Switch(None), "Activity")];
        common.extend(Key::ALL.map(|key| entry(Cell::Key(key), label(key))));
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

    pub fn entry(&self, cell: Cell) -> Option<&Entry> {
        self.pages.iter().flatten().find(|entry| entry.cell == cell)
    }

    pub fn set(&mut self, cell: Cell, input: Input) {
        let mut entries = self.pages.iter_mut().flatten();
        if let Some(entry) = entries.find(|entry| entry.cell == cell) {
            entry.input = input;
            self.take(cell);
        }
    }

    pub fn take(&mut self, cell: Cell) {
        let typed = |cell| self.entry(cell).map_or("", |entry| entry.input.text());
        let text = match (cell, typed(cell)) {
            (Cell::Line(..), text) if text.trim().is_empty() => NONE,
            (_, text) => text,
        };
        let made = match cell {
            Cell::Key(key) => Change::key(key, text),
            Cell::Line(state, field) | Cell::Picture(state, field) => {
                Change::field(state, field, &[text])
            }
            Cell::Text(state, field) | Cell::Opens(state, field) => {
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
                self.drop_default(cell);
                None
            }
            Err(error) => Some(error),
        };
        // A button is two entries
        let field = cell.default();
        for entry in self.pages.iter_mut().flatten() {
            if entry.cell.default() == field {
                entry.error.clone_from(&error);
            }
        }
    }

    pub fn flip(&mut self, cell: Cell) {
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
            self.drop_default(cell);
        }
    }

    /// What was typed back to its default is not kept.
    fn drop_default(&mut self, cell: Cell) {
        let Some(change) = cell.default() else {
            return;
        };
        let (made, usual) = (self.draft.settings(), Settings::default());
        let cells = self.pages.iter().flatten().map(|entry| entry.cell);
        let mut cells = cells.filter(|cell| cell.default().as_ref() == Some(&change));
        if cells.all(|cell| {
            cell.typed(made) == cell.typed(&usual) && cell.switched(made) == cell.switched(&usual)
        }) {
            self.draft.make(change);
        }
    }

    pub fn put_default(&mut self, cell: Cell) {
        let Some(change) = cell.default() else {
            return;
        };
        self.draft.make(change.clone());
        for entry in self.pages.iter_mut().flatten() {
            if entry.cell.default().as_ref() == Some(&change) {
                entry.input = entry.cell.typed(self.draft.settings()).into();
                entry.error = None;
            }
        }
    }

    /// Goes to something that is wrong.
    pub fn find_error(&mut self) -> bool {
        for (page, entries) in self.pages.iter().enumerate() {
            if let Some(row) = entries.iter().position(|entry| entry.error.is_some()) {
                (self.page, self.row) = (page, row);
                return true;
            }
        }
        false
    }
}
