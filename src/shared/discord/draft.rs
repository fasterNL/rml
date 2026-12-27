//! Changes of the settings that are tried before they are kept.

use serde_json::Value;

use super::super::Outcome;
use super::settings::{Change, Settings, change, make, stored};

#[derive(Clone, Debug)]
pub struct Draft {
    value: Value,
    changes: Vec<Change>,
    settings: Settings,
}

impl Draft {
    pub fn read() -> Self {
        Self::of(stored())
    }

    pub fn of(value: Value) -> Self {
        Self {
            settings: Settings::of(&value),
            value,
            changes: Vec::new(),
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn make(&mut self, change: Change) {
        make(&mut self.value, &change);
        self.settings = Settings::of(&self.value);
        self.changes.retain(|old| !old.is_undone_by(&change));
        self.changes.push(change);
    }

    pub fn is_changed(&self) -> bool {
        !self.changes.is_empty()
    }

    pub fn save(&self) -> Outcome<()> {
        change(&self.changes)
    }
}
