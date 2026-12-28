//! Directories and appearance settings.

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::*;

impl App {
    fn open_theme_picker(&mut self) {
        if !self.free() {
            return;
        }
        let items = (0..super::super::ui::theme_count())
            .map(|index| (super::super::ui::theme_name(index), Act::Theme(index)))
            .map(|(label, act)| MenuItem {
                label: label.into(),
                act,
            })
            .collect();
        let mut list = List::of(items);
        list.select(self.theme_index);
        self.overlay = Overlay::ThemePicker {
            list,
            original: self.theme_index,
        };
    }

    pub(super) fn choose_theme(&mut self, index: usize) -> Vec<Effect> {
        if index >= super::super::ui::theme_count() {
            self.error("that theme is no longer available");
            return Vec::new();
        }
        self.theme_index = index;
        let name = super::super::ui::theme_name(index).to_owned();
        self.start_job("saving theme", Effect::SaveTheme(name))
    }

    pub fn active_background(&self) -> BackgroundEffect {
        if let Overlay::BackgroundPicker(list) = &self.overlay
            && let Some(effect) = list.current()
        {
            return *effect;
        }
        self.background_override.unwrap_or(self.background_effect)
    }

    pub(super) fn toggle_background(&mut self) {
        self.background_override = match (self.background_override, self.background_effect) {
            (Some(_), _) => None,
            (None, BackgroundEffect::Off) => Some(BackgroundEffect::default()),
            (None, _) => Some(BackgroundEffect::Off),
        };
        self.info(format!(
            "background effect: {}",
            self.active_background().name()
        ));
    }

    fn open_background_picker(&mut self) {
        if !self.free() {
            return;
        }
        let mut list = List::of(BackgroundEffect::ALL.to_vec());
        list.select_where(|effect| *effect == self.active_background());
        self.overlay = Overlay::BackgroundPicker(list);
    }

    pub(super) fn choose_background(&mut self, effect: BackgroundEffect) -> Vec<Effect> {
        let work = self.start_job("saving background effect", Effect::SaveBackground(effect));
        if !work.is_empty() {
            self.background_effect = effect;
            self.background_override = None;
        }
        work
    }

    /// Says what a flag of this run changes about the stored switches.
    pub(super) fn settings_rows(&self, mut rows: Vec<SettingRow>) -> Vec<SettingRow> {
        for row in &mut rows {
            let (flag, on) = match row.key {
                "offline" => (self.flags.offline, self.offline),
                "images" => (self.flags.no_images, self.images_shown()),
                _ => continue,
            };
            row.overridden = flag;
            row.effective = if on { "on" } else { "off" }.into();
        }
        rows
    }

    /// Stores the other value of a switch and uses it at once, unless a flag says
    /// otherwise for this run.
    fn flip(&mut self, key: &'static str, on: bool) -> Vec<Effect> {
        let mut work = self.start_job("saving the setting", Effect::SaveSwitch(key, on));
        if work.is_empty() {
            return work;
        }
        match key {
            "images" => self.stored.no_images = !on,
            _ => self.stored.offline = on,
        }
        self.offline = self.flags.offline || self.stored.offline;
        // Pictures on screen have to go
        work.push(Effect::Redraw);
        work
    }

    pub(super) fn load_settings(&mut self) -> Vec<Effect> {
        self.requests.settings = self.next();
        self.settings.loading = true;
        self.requests.sizes = self.next();
        self.sizes.clear();
        self.counting = true;
        vec![
            Effect::LoadSettings(self.requests.settings),
            Effect::LoadSizes(self.requests.sizes),
        ]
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
        if key.code != KeyCode::Char('/') && self.settings.key(key, 7) {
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
        match (row.key, key.code) {
            ("theme", KeyCode::Enter) => self.open_theme_picker(),
            ("background_effect", KeyCode::Enter) => self.open_background_picker(),
            ("offline" | "images", KeyCode::Enter | KeyCode::Char(' ')) => {
                return self.flip(row.key, row.configured != "on");
            }
            #[cfg(feature = "discord")]
            ("discord", KeyCode::Enter | KeyCode::Char(' ')) => {
                return self.fetch("reading the settings", Effect::LoadDiscord);
            }
            ("theme" | "background_effect" | "offline" | "images" | "discord", code) => {
                return self.other_key(code);
            }
            _ => return self.directory_key(row, key.code),
        }
        Vec::new()
    }

    fn directory_key(&mut self, row: SettingRow, code: KeyCode) -> Vec<Effect> {
        match code {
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
