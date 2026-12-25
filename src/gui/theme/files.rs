//! The themes there are: those in the program and those of the user.

use std::path::Path;

use serde_json::Value;

use super::derive::Theme;
use crate::shared::text::clean;

/// The theme of the design; the terminal interface has no use for it.
const OWN: (&str, &str) = ("rml.json", include_str!("../../../assets/gui/rml.json"));

/// The largest theme file read.
const LIMIT: u64 = 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Themes {
    list: Vec<Theme>,
    /// What is wrong with files of the user.
    pub problems: Vec<String>,
}

impl Themes {
    pub fn bundled() -> Self {
        let files = std::iter::once(&OWN).chain(crate::themes::DEFAULTS);
        let read = |(file, text): &(&str, &str)| {
            let value: Value = serde_json::from_str(text).ok()?;
            Theme::parse(&value, file)
        };
        Self {
            list: files.filter_map(read).collect(),
            problems: Vec::new(),
        }
    }

    /// Those of the program and of `dir`; a file there replaces a theme of its name.
    pub fn load(dir: &Path) -> Self {
        let mut themes = Self::bundled();
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == "json"))
            .collect();
        files.sort();
        for path in files {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            match read(&path).and_then(|v| Theme::parse(&v, &stem)) {
                Some(theme) => {
                    let same = |t: &Theme| t.name.eq_ignore_ascii_case(&theme.name);
                    themes.list.retain(|t| !same(t));
                    themes.list.push(theme);
                }
                None => themes.problems.push(clean(&path.display().to_string())),
            }
        }
        themes
    }

    /// The theme called `name`, or the first.
    pub fn named(&self, name: &str) -> &Theme {
        let same = |t: &&Theme| t.name.eq_ignore_ascii_case(name);
        self.list.iter().find(same).unwrap_or(&self.list[0])
    }

    #[cfg(test)]
    pub fn all(&self) -> &[Theme] {
        &self.list
    }
}

fn read(path: &Path) -> Option<Value> {
    let data = std::fs::metadata(path).ok()?;
    if !data.is_file() || data.len() > LIMIT {
        return None;
    }
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}
