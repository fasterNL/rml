//! The directories of `paths.json`.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::*;

impl App {
    pub(super) fn load_settings(&mut self) -> Vec<Effect> {
        self.requests.settings = self.next();
        self.settings.loading = true;
        vec![Effect::LoadSettings(self.requests.settings)]
    }

    /// Asks before `paths.json` is written; `None` puts the default back.
    pub(super) fn confirm_setting(&mut self, key: &'static str, value: Option<String>) {
        let Some(row) = self.settings.all().iter().find(|r| r.key == key) else {
            return;
        };
        let new = value.clone().unwrap_or_else(|| row.default.clone());
        let mut lines = vec![
            format!("{key}: {}", row.configured),
            format!("     now: {new}"),
            String::new(),
            "Files are not moved: what is in the old directory stays there.".into(),
        ];
        if row.overridden {
            lines.push(format!(
                "This session keeps using {}, given when it was started.",
                row.effective
            ));
        }
        self.confirm("Save to paths.json", lines, Effect::SetPath(key, value));
    }

    pub(super) fn settings_key(&mut self, key: KeyEvent) -> Vec<Effect> {
        // Six rows need no filter
        if key.code != KeyCode::Char('/') && self.settings.key(key, 6) {
            return Vec::new();
        }
        match key.code {
            KeyCode::Char('R') => return self.load_settings(),
            KeyCode::Char('m') => {
                let form = |path| Act::Form(path, Vec::new());
                self.open_menu(
                    "Configuration",
                    vec![
                        ("Check directories and Java", form("doctor")),
                        ("Clean shared files", form("clean")),
                        ("Write the missing keys, or all defaults", form("init")),
                        ("Show the directories as JSON", form("config show")),
                        ("Where paths.json is", form("config path")),
                    ],
                );
                return Vec::new();
            }
            _ => {}
        }
        let Some(row) = self.settings.current().cloned() else {
            return self.other_key(key.code);
        };
        match key.code {
            KeyCode::Enter | KeyCode::Char('e') => {
                self.overlay = Overlay::Prompt {
                    kind: Prompt::Setting(row.key),
                    input: row.configured.into(),
                };
            }
            KeyCode::Char('u') => {
                if row.configured == row.default {
                    self.info(format!("{} already is the default", row.key));
                } else {
                    self.confirm_setting(row.key, None);
                }
            }
            KeyCode::Char('w') => {
                if row.overridden {
                    self.confirm_setting(row.key, Some(row.effective));
                } else {
                    self.info("only a directory given for this session can be saved with w");
                }
            }
            code => return self.other_key(code),
        }
        Vec::new()
    }
}
