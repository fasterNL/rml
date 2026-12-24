//! Lists that are moved in and filtered.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::super::input::Input;

/// Something shown in a [`List`].
pub trait Row {
    /// What tells it from the others: the selection stays on it when the list
    /// is read again.
    fn id(&self) -> String;

    /// What a filter looks at.
    fn text(&self) -> String {
        self.id()
    }
}

#[derive(Debug)]
pub struct List<T> {
    all: Vec<T>,
    /// Indexes of those that match the filter.
    view: Vec<usize>,
    pub selected: usize,
    /// The next rows are others: their selection starts at the top.
    fresh: bool,
    pub loading: bool,
    /// Why there is nothing.
    pub error: Option<String>,
    pub query: Input,
    pub editing: bool,
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            view: Vec::new(),
            selected: 0,
            fresh: false,
            loading: false,
            error: None,
            query: Input::default(),
            editing: false,
        }
    }
}

/// Where a movement key leads from `at` in a list of `len` rows.
pub fn moved(code: KeyCode, at: usize, page: usize, len: usize) -> Option<usize> {
    let to = match code {
        KeyCode::Up | KeyCode::Char('k') => at.saturating_sub(1),
        KeyCode::Down | KeyCode::Char('j') => at.saturating_add(1),
        KeyCode::PageUp => at.saturating_sub(page),
        KeyCode::PageDown => at.saturating_add(page),
        KeyCode::Home | KeyCode::Char('g') => 0,
        KeyCode::End | KeyCode::Char('G') => usize::MAX,
        _ => return None,
    };
    Some(to.min(len.saturating_sub(1)))
}

impl<T: Row> List<T> {
    pub fn of(items: Vec<T>) -> Self {
        let mut list = Self::default();
        list.set(items);
        list
    }

    pub fn len(&self) -> usize {
        self.view.len()
    }

    /// Without the filter.
    pub fn total(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.view.is_empty()
    }

    pub fn all(&self) -> &[T] {
        &self.all
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.view.iter().map(|&i| &self.all[i])
    }

    pub fn current(&self) -> Option<&T> {
        self.view.get(self.selected).map(|&i| &self.all[i])
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index.min(self.view.len().saturating_sub(1));
    }

    /// Selects the first row for which this holds, if it is shown.
    pub fn select_where(&mut self, wanted: impl Fn(&T) -> bool) -> bool {
        let found = self.iter().position(wanted);
        if let Some(at) = found {
            self.selected = at;
        }
        found.is_some()
    }

    fn refilter(&mut self) {
        let words: Vec<String> = self
            .query
            .text()
            .to_lowercase()
            .split_whitespace()
            .map(str::to_string)
            .collect();
        self.view = (0..self.all.len())
            .filter(|&i| {
                words.is_empty() || {
                    let text = self.all[i].text().to_lowercase();
                    words.iter().all(|w| text.contains(w.as_str()))
                }
            })
            .collect();
        // What is called so comes before what only mentions it
        let query = words.join(" ");
        if !words.is_empty() {
            self.view.sort_by_key(|&i| {
                let id = self.all[i].id().to_lowercase();
                (!id.starts_with(&query), !id.contains(&query))
            });
        }
        self.select(self.selected);
    }

    /// Goes to the top and stays there when the rows of another page come.
    pub fn restart(&mut self) {
        self.selected = 0;
        self.fresh = true;
    }

    /// Replaces the rows and keeps the selection.
    pub fn set(&mut self, items: Vec<T>) {
        let fresh = std::mem::take(&mut self.fresh);
        let keep = self.current().filter(|_| !fresh).map(Row::id);
        if fresh {
            self.selected = 0;
        }
        self.loading = false;
        self.error = None;
        self.all = items;
        self.refilter();
        if let Some(id) = keep {
            self.select_where(|row| row.id() == id);
        }
    }

    pub fn fail(&mut self, error: String) {
        self.loading = false;
        self.error = Some(error);
    }

    pub fn filter(&mut self, text: &str) {
        self.query = text.into();
        self.refilter();
    }

    pub fn paste(&mut self, text: &str) {
        self.query.insert(text);
        self.refilter();
    }

    /// Handles moving and filtering.
    pub fn key(&mut self, key: KeyEvent, page: usize) -> bool {
        if self.editing {
            match key.code {
                KeyCode::Enter => self.editing = false,
                KeyCode::Esc => {
                    self.editing = false;
                    self.filter("");
                }
                KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown => {
                    self.selected = moved(key.code, self.selected, page, self.len()).unwrap_or(0);
                }
                // The key that starts it, pressed out of habit
                KeyCode::Char('/') if self.query.is_empty() => {}
                _ => {
                    if self.query.key(key) {
                        self.selected = 0;
                        self.refilter();
                    }
                }
            }
            return true;
        }
        match key.code {
            KeyCode::Char('/') => {
                self.editing = true;
                true
            }
            KeyCode::Esc if !self.query.is_empty() => {
                self.filter("");
                true
            }
            code => match moved(code, self.selected, page, self.len()) {
                Some(to) => {
                    self.selected = to;
                    true
                }
                None => false,
            },
        }
    }
}
