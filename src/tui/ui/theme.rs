//! Theme roles and loading of user supplied theme files.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colors {
    None,
    Basic,
    True,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub colors: Colors,
    pub theme_index: usize,
}

#[derive(Clone, Debug)]
pub struct ThemeFile {
    pub name: String,
    roles: HashMap<String, (u8, u8, u8)>,
}

static THEMES: OnceLock<Vec<ThemeFile>> = OnceLock::new();
const ROLE_NAMES: &[&str] = &[
    "tabs",
    "brand",
    "hints",
    "components",
    "panel_title",
    "panel_border",
    "selection",
    "background_effects",
    "accent",
    "info",
    "warning",
    "error",
    "success",
    "special",
    "quiet",
];

fn themes() -> &'static [ThemeFile] {
    THEMES.get_or_init(Vec::new)
}
pub fn theme_count() -> usize {
    themes().len().max(1)
}
pub fn theme_name(index: usize) -> &'static str {
    themes()
        .get(index % theme_count())
        .map_or("(no themes; run rml init)", |t| t.name.as_str())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Accent,
    Info,
    Warn,
    Bad,
    Special,
    Quiet,
}

impl Tone {
    fn role(self) -> &'static str {
        match self {
            Self::Accent => "accent",
            Self::Info => "info",
            Self::Warn => "warning",
            Self::Bad => "error",
            Self::Special => "special",
            Self::Quiet => "quiet",
        }
    }
}

impl Theme {
    pub fn new(colors: Colors) -> Self {
        Self {
            colors,
            theme_index: 0,
        }
    }
    pub fn with_theme(mut self, theme_index: usize) -> Self {
        self.theme_index = theme_index % theme_count();
        self
    }

    /// Read theme files from `rml/themes`; the active theme is in `rml/tui.json`.
    pub fn load_theme_config(&mut self) -> (usize, bool) {
        let dir = musutils::fs::config::config_dir("rml").join("themes");
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        files.sort();
        let fallback = crate::themes::DEFAULTS
            .iter()
            .find(|(file, _)| *file == "meadow.json")
            .and_then(|(_, data)| serde_json::from_str::<serde_json::Value>(data).ok())
            .and_then(|v| theme_from_value(&v, &HashMap::new()))
            .map_or_else(HashMap::new, |t| t.roles);
        let mut loaded: Vec<ThemeFile> = files
            .iter()
            .filter_map(|path| {
                let data = std::fs::read(path).ok()?;
                let value: serde_json::Value = serde_json::from_slice(&data).ok()?;
                let name = value
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .or_else(|| path.file_stem()?.to_str().map(str::to_owned))?;
                let mut theme = theme_from_value(&value, &fallback)?;
                theme.name = name;
                Some(theme)
            })
            .collect();
        if loaded.is_empty() {
            loaded = crate::themes::DEFAULTS
                .iter()
                .filter_map(|(file, data)| {
                    let value: serde_json::Value = serde_json::from_str(data).ok()?;
                    let name = value
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_owned)
                        .or_else(|| {
                            std::path::Path::new(file)
                                .file_stem()?
                                .to_str()
                                .map(str::to_owned)
                        })?;
                    let mut theme = theme_from_value(&value, &fallback)?;
                    theme.name = name;
                    Some(theme)
                })
                .collect();
        }
        let _ = THEMES.set(loaded);
        let config = musutils::fs::config::config_path("rml", "tui.json");
        let value: serde_json::Value = std::fs::read(config)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let selected = value
            .get("theme")
            .or_else(|| value.get("palette"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Meadow");
        let index = themes()
            .iter()
            .position(|t| t.name.eq_ignore_ascii_case(selected))
            .unwrap_or(0);
        let effects = value
            .get("background_effects")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        (index, effects)
    }

    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Self {
        let set = |name: &str| get(name).is_some_and(|v| !v.is_empty());
        let term = get("TERM").unwrap_or_default();
        let all = get("COLORTERM").is_some_and(|v| v == "truecolor" || v == "24bit")
            || ["kitty", "ghostty", "direct", "foot", "alacritty", "wezterm"]
                .iter()
                .any(|name| term.contains(name))
            || set("WT_SESSION");
        Self::new(if set("NO_COLOR") {
            Colors::None
        } else if all {
            Colors::True
        } else {
            Colors::Basic
        })
    }

    fn rgb(self, role: &str) -> (u8, u8, u8) {
        themes()
            .get(self.theme_index % theme_count())
            .and_then(|t| t.roles.get(role))
            .copied()
            .or_else(|| {
                themes()
                    .get(self.theme_index % theme_count())
                    .and_then(|t| t.roles.get("accent"))
                    .copied()
            })
            .unwrap_or((220, 220, 220))
    }
    fn basic(self, role: &str) -> Color {
        const COLORS: [(Color, (u8, u8, u8)); 8] = [
            (Color::Black, (0, 0, 0)),
            (Color::Red, (205, 49, 49)),
            (Color::Green, (13, 188, 121)),
            (Color::Yellow, (229, 229, 16)),
            (Color::Blue, (36, 114, 200)),
            (Color::Magenta, (188, 63, 188)),
            (Color::Cyan, (17, 168, 205)),
            (Color::White, (229, 229, 229)),
        ];
        let rgb = self.rgb(role);
        COLORS
            .iter()
            .min_by_key(|(_, c)| {
                let (r, g, b) = (
                    i32::from(rgb.0) - i32::from(c.0),
                    i32::from(rgb.1) - i32::from(c.1),
                    i32::from(rgb.2) - i32::from(c.2),
                );
                r * r + g * g + b * b
            })
            .map(|(c, _)| *c)
            .unwrap_or(Color::Reset)
    }
    pub fn role(self, role: &str) -> Style {
        match self.colors {
            Colors::None => Style::new(),
            Colors::Basic => Style::new().fg(self.basic(role)),
            Colors::True => {
                let (r, g, b) = self.rgb(role);
                Style::new().fg(Color::Rgb(r, g, b))
            }
        }
    }
    pub fn tone(self, tone: Tone) -> Style {
        if tone == Tone::Quiet && self.colors == Colors::None {
            return Style::new().add_modifier(Modifier::DIM);
        }
        self.role(tone.role())
    }
    pub fn strong(self, tone: Tone) -> Style {
        self.tone(tone).add_modifier(Modifier::BOLD)
    }
    pub fn dim(self) -> Style {
        self.tone(Tone::Quiet)
    }
    pub fn tab(self) -> Style {
        self.role("tabs").add_modifier(Modifier::BOLD)
    }
    pub fn hint(self) -> Style {
        self.role("hints").add_modifier(Modifier::BOLD)
    }
    pub fn brand(self) -> Style {
        self.role("brand").add_modifier(Modifier::BOLD)
    }
    pub fn component(self) -> Style {
        self.role("components")
    }
    pub fn border(self) -> Style {
        self.role("panel_border")
    }
    pub fn cursor(self) -> Style {
        let (r, g, b) = self.rgb("selection");
        match self.colors {
            Colors::True => Style::new().bg(Color::Rgb(r / 5 + 8, g / 5 + 8, b / 5 + 8)),
            _ => Style::new().add_modifier(Modifier::REVERSED),
        }
    }
    pub fn active(self) -> Style {
        let (r, g, b) = self.rgb("tabs");
        match self.colors {
            Colors::True => {
                let fg = if u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114 > 145_000 {
                    Color::Black
                } else {
                    Color::White
                };
                Style::new()
                    .fg(fg)
                    .bg(Color::Rgb(r, g, b))
                    .add_modifier(Modifier::BOLD)
            }
            Colors::Basic => Style::new()
                .fg(self.basic("tabs"))
                .add_modifier(Modifier::BOLD | Modifier::REVERSED),
            Colors::None => Style::new().add_modifier(Modifier::BOLD | Modifier::REVERSED),
        }
    }
    pub fn badge(self, text: &str, tone: Tone) -> Span<'static> {
        if self.colors == Colors::True {
            let (r, g, b) = self.rgb(tone.role());
            Span::styled(
                format!(" {text} "),
                Style::new().fg(Color::Rgb(r, g, b)).bg(Color::Rgb(
                    r / 5 + 14,
                    g / 5 + 14,
                    b / 5 + 14,
                )),
            )
        } else {
            Span::styled(format!("[{text}]"), self.tone(tone))
        }
    }
    pub fn tile(self, _name: &str) -> Color {
        let (r, g, b) = self.rgb("components");
        match self.colors {
            Colors::None => Color::Reset,
            Colors::Basic => self.basic("components"),
            Colors::True => Color::Rgb(r / 2, g / 2, b / 2),
        }
    }
}

fn theme_from_value(
    value: &serde_json::Value,
    fallback: &HashMap<String, (u8, u8, u8)>,
) -> Option<ThemeFile> {
    let obj = value.as_object()?;
    let name = obj
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Custom")
        .to_owned();
    let roles_obj = obj
        .get("roles")
        .and_then(serde_json::Value::as_object)
        .unwrap_or(obj);
    let mut roles = fallback.clone();
    if let Some(color) = roles_obj
        .get("color")
        .and_then(serde_json::Value::as_str)
        .and_then(parse_hex)
    {
        for role in ROLE_NAMES {
            roles.insert((*role).into(), color);
        }
    } else {
        for (role, value) in roles_obj {
            if let Some(color) = value.as_str().and_then(parse_hex) {
                roles.insert(role.clone(), color);
            }
        }
        for role in ROLE_NAMES {
            if let Some(value) = roles_obj.get(*role) {
                roles.insert((*role).into(), parse_hex(value.as_str()?)?);
            }
        }
        // Support the old status role names while themes are migrated.
        if let Some(value) = roles_obj.get("warn") {
            roles.insert("warning".into(), parse_hex(value.as_str()?)?);
        }
        if let Some(value) = roles_obj.get("bad") {
            roles.insert("error".into(), parse_hex(value.as_str()?)?);
        }
    }
    Some(ThemeFile { name, roles })
}

fn parse_hex(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some((
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ))
}
