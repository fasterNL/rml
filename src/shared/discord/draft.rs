//! Changes of the settings that are tried before they are kept.

use std::path::Path;

use serde_json::Value;

use super::super::{Outcome, config};
use super::launcher::settings_changed;
use super::settings::{Change, FILE, Settings, make};

#[derive(Clone, Debug)]
pub struct Draft {
    value: Value,
    changes: Vec<Change>,
    settings: Settings,
}

impl Draft {
    /// `dir` is where rml keeps its settings.
    pub fn read(dir: &Path) -> Self {
        Self::of(config::read_at(&dir.join(FILE)))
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

    pub fn save(&self, dir: &Path) -> Outcome<()> {
        config::update_at(&dir.join(FILE), |stored| {
            for change in &self.changes {
                let Change::Switch(..) = change else {
                    make(stored, change);
                    continue;
                };
                // Switched on once more, every state would be on
                for key in ["enabled", "off"] {
                    stored[key] = self.value[key].clone();
                }
            }
        })?;
        settings_changed();
        Ok(())
    }
}
