//! What can be written into the field of a form, and choosing from it.

use std::path::PathBuf;

use clap_complete::engine::ArgValueCompleter;

use super::form::{Form, Kind, Value, quoted};

/// How a saved profile of Ely.by is marked, here and in the shell.
pub use crate::cli::completion::ELY;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Candidate {
    pub value: String,
    pub help: String,
}

impl Candidate {
    pub fn new(value: impl Into<String>, help: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            help: help.into(),
        }
    }
}

/// The values that the shell completes for an argument.
#[derive(Clone)]
pub struct Completer(pub ArgValueCompleter);

impl std::fmt::Debug for Completer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Completer")
    }
}

/// What has to be read to suggest something for a field.
#[derive(Debug, Clone)]
pub struct Ask {
    pub command: String,
    pub id: String,
    /// What the answer depends on: the directory or word typed, or another field.
    pub about: String,
    pub completer: Option<Completer>,
    /// The value is a path, and has to be a directory.
    pub path: bool,
    pub directory: bool,
    pub game_dir: Option<PathBuf>,
    pub offline: bool,
}

/// The suggestions of the active field.
#[derive(Debug, Clone, Default)]
pub struct Suggest {
    found: Vec<Candidate>,
    /// The field and [`Ask::about`] they are for.
    asked: Option<(usize, String)>,
    pub waiting: bool,
    /// What was typed before one was chosen, and which one it is.
    picked: Option<(String, usize)>,
    /// Nothing was typed since the field was entered: everything is suggested.
    typed: bool,
}

/// Arguments that hold several words in one text.
fn words(id: &str) -> bool {
    matches!(id, "jvm_args" | "game_args")
}

/// Where the last word starts.
fn last_word(text: &str) -> usize {
    text.rfind(char::is_whitespace).map_or(0, |at| {
        at + text[at..].chars().next().map_or(1, char::len_utf8)
    })
}

/// Everything up to the last separator.
fn parent(text: &str) -> &str {
    text.rfind(std::path::is_separator)
        .map_or("", |at| &text[..=at])
}

impl Form {
    fn text(&self) -> Option<&str> {
        match self.values.get(self.at)? {
            Value::Text(input) | Value::Optional(_, input) => Some(input.text()),
            Value::Flag(_) | Value::Choice(_) => None,
        }
    }

    /// What was typed, without a chosen suggestion.
    fn base(&self) -> Option<&str> {
        let text = self.text()?;
        Some(self.suggest.picked.as_ref().map_or(text, |p| p.0.as_str()))
    }

    fn several(&self) -> bool {
        let field = &self.spec.fields[self.at];
        field.kind == Kind::Many || words(&field.id)
    }

    /// The part of the text that a suggestion replaces.
    fn needle(&self) -> &str {
        let base = self.base().unwrap_or_default();
        match (self.suggest.typed, self.several()) {
            (false, _) => "",
            (true, true) => &base[last_word(base)..],
            (true, false) => base.trim_start(),
        }
    }

    /// What to read now, if that was not asked before.
    pub fn ask(&mut self, game_dir: Option<PathBuf>, offline: bool) -> Option<Ask> {
        let field = self.spec.fields.get(self.at)?;
        let command = self.spec.title();
        let text = self.base().filter(|_| !field.secret)?;
        let written = |id: &str| self.value(id).unwrap_or_default();
        let about = match field.id.as_str() {
            // Only a list has several words: a path can contain spaces
            _ if field.path && self.several() => parent(&text[last_word(text)..]).to_string(),
            _ if field.path => parent(text.trim_start()).to_string(),
            "fabric" | "quilt" | "neoforge" | "forge" => written("version_id"),
            "backup" => written("world"),
            "world" if command == "server create" => written("from_instance"),
            // What a modpack keeps depends on the instance and the other version
            "take" if command == "instance upgrade" => {
                format!("{}\n{}", written("name"), written("archive"))
            }
            "files" if command == "instance repair" => {
                format!("{}\n{}", written("name"), written("pack"))
            }
            "core_version" if command.starts_with("server") => {
                let server = self.server.as_ref();
                let or = |id: &str, stored: Option<&String>| {
                    self.value(id)
                        .or_else(|| stored.cloned())
                        .unwrap_or_default()
                };
                let core = or("core", server.map(|s| &s.1));
                let version = or("version_id", server.map(|s| &s.0));
                format!("{core} {version}")
            }
            "tag" | "uploader" | "term" if command.starts_with("ely") => {
                text[last_word(text)..].to_string()
            }
            _ => String::new(),
        };
        let key = (self.at, about);
        if self.suggest.asked.as_ref() == Some(&key) {
            return None;
        }
        let ask = Ask {
            command,
            id: field.id.clone(),
            about: key.1.clone(),
            completer: field.completer.clone(),
            path: field.path,
            directory: field.directory,
            game_dir,
            offline,
        };
        self.suggest.found = field
            .values
            .iter()
            .map(|(value, help)| Candidate::new(value, help))
            .collect();
        self.suggest.asked = Some(key);
        self.suggest.waiting = true;
        Some(ask)
    }

    pub fn suggested(&mut self, found: Vec<Candidate>) {
        self.suggest.waiting = false;
        if !found.is_empty() {
            // Another list would make the number mean something else
            self.suggest.picked = None;
            self.suggest.found = found;
        }
    }

    /// Whether the answer is there and holds nothing at all.
    pub fn nothing_to_suggest(&self) -> bool {
        self.suggest.asked.is_some() && !self.suggest.waiting && self.suggest.found.is_empty()
    }

    /// What fits the text, and which of it is chosen.
    pub fn suggestions(&self) -> (Vec<Candidate>, Option<usize>) {
        let Some(field) = self.spec.fields.get(self.at) else {
            return Default::default();
        };
        if let (Kind::Choice(values), Value::Choice(at)) = (&field.kind, &self.values[self.at]) {
            let all = values.iter().map(|(v, help)| Candidate::new(v, help));
            return (all.collect(), *at);
        }
        if self.suggest.asked.as_ref().is_none_or(|a| a.0 != self.at) {
            return Default::default();
        }
        let needle = self.needle().to_lowercase();
        let mut found: Vec<Candidate> = self
            .suggest
            .found
            .iter()
            .filter(|c| c.value.to_lowercase().contains(&needle))
            .cloned()
            .collect();
        found.sort_by_key(|c| !c.value.to_lowercase().starts_with(&needle));
        let chosen = self.suggest.picked.as_ref().map(|p| p.1);
        // Typed in full, there is nothing to suggest
        if chosen.is_none() && found.len() == 1 && found[0].value.to_lowercase() == needle {
            found.clear();
        }
        (found, chosen)
    }

    /// Takes the next suggestion, or the one before. After the last comes what was
    /// typed. `false` if there is none.
    pub(crate) fn pick(&mut self, forward: bool) -> bool {
        let (found, chosen) = self.suggestions();
        let Some(last) = found.len().checked_sub(1) else {
            return false;
        };
        let several = self.several();
        let base = self.base().unwrap_or_default().to_string();
        let to = match (chosen, forward) {
            (None, true) => {
                // After the value that is there already
                let here = found
                    .iter()
                    .position(|c| !several && !self.suggest.typed && c.value == base);
                Some(here.map_or(0, |at| (at + 1) % found.len()))
            }
            (None, false) => Some(last),
            (Some(at), true) => Some(at + 1).filter(|at| *at <= last),
            (Some(at), false) => at.checked_sub(1),
        };
        self.take(&found, base, to)
    }

    /// Takes the suggestion of this number, as [`Form::suggestions`] lists them.
    pub fn choose(&mut self, at: usize) -> bool {
        let found = self.suggestions().0;
        if at >= found.len() {
            return false;
        }
        let base = self.base().unwrap_or_default().to_string();
        self.take(&found, base, Some(at))
    }

    fn take(&mut self, found: &[Candidate], base: String, to: Option<usize>) -> bool {
        let several = self.several();
        let field = &self.spec.fields[self.at];
        if matches!(field.kind, Kind::Choice(_)) {
            self.values[self.at] = Value::Choice(to);
            return true;
        }
        let text = match to.map(|at| &found[at].value) {
            None => base.clone(),
            Some(value) if several => {
                let value = match field.kind {
                    Kind::Many => quoted(value),
                    _ => value.clone(),
                };
                match base.trim_end() {
                    kept if !self.suggest.typed && !kept.is_empty() => format!("{kept} {value}"),
                    _ => format!("{}{value}", &base[..last_word(&base)]),
                }
            }
            Some(value) => value.clone(),
        };
        // The two kinds of accounts are kept apart
        if let Some(at) = to.filter(|_| field.id == "profile")
            && let Some(ely) = self.position("ely")
        {
            self.values[ely] = Value::Flag(found[at].help == ELY);
        }
        match &mut self.values[self.at] {
            Value::Text(input) => *input = text.into(),
            Value::Optional(on, input) => {
                *on = !text.is_empty();
                *input = text.into();
            }
            _ => return false,
        }
        self.suggest.picked = to.map(|at| (base, at));
        self.error = None;
        true
    }

    /// The text was changed by hand.
    pub(crate) fn edited(&mut self) {
        self.suggest.picked = None;
        self.suggest.typed = true;
    }

    /// Another field is active.
    pub(crate) fn entered(&mut self) {
        self.suggest = Suggest::default();
    }
}
