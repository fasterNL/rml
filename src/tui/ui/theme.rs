//! Colours, with a meaning that stays without them.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colors {
    /// `NO_COLOR`.
    None,
    /// The sixteen of any terminal.
    Basic,
    True,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub colors: Colors,
}

/// What a colour says.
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
    fn rgb(self) -> (u8, u8, u8) {
        match self {
            Self::Accent => (104, 211, 145),
            Self::Info => (99, 200, 224),
            Self::Warn => (240, 192, 96),
            Self::Bad => (242, 108, 108),
            Self::Special => (182, 148, 246),
            Self::Quiet => (134, 146, 160),
        }
    }

    fn basic(self) -> Color {
        match self {
            Self::Accent => Color::Green,
            Self::Info => Color::Cyan,
            Self::Warn => Color::Yellow,
            Self::Bad => Color::Red,
            Self::Special => Color::Magenta,
            Self::Quiet => Color::Reset,
        }
    }
}

/// Backgrounds of the tiles that stand for missing icons.
const TILES: [(u8, u8, u8); 8] = [
    (58, 110, 84),
    (52, 98, 128),
    (112, 82, 142),
    (142, 92, 58),
    (128, 64, 84),
    (72, 88, 146),
    (104, 112, 58),
    (62, 116, 118),
];

const BASIC_TILES: [Color; 6] = [
    Color::Green,
    Color::Blue,
    Color::Magenta,
    Color::Red,
    Color::Cyan,
    Color::Yellow,
];

impl Theme {
    pub fn new(colors: Colors) -> Self {
        Self { colors }
    }

    /// Colour unless `NO_COLOR` is set to something; all of them only where the
    /// terminal says so.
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

    pub fn tone(self, tone: Tone) -> Style {
        match self.colors {
            Colors::None if tone == Tone::Quiet => Style::new().add_modifier(Modifier::DIM),
            Colors::Basic if tone == Tone::Quiet => Style::new().add_modifier(Modifier::DIM),
            Colors::None => Style::new(),
            Colors::Basic => Style::new().fg(tone.basic()),
            Colors::True => {
                let (r, g, b) = tone.rgb();
                Style::new().fg(Color::Rgb(r, g, b))
            }
        }
    }

    pub fn strong(self, tone: Tone) -> Style {
        self.tone(tone).add_modifier(Modifier::BOLD)
    }

    pub fn dim(self) -> Style {
        self.tone(Tone::Quiet)
    }

    pub fn border(self) -> Style {
        match self.colors {
            Colors::True => Style::new().fg(Color::Rgb(74, 86, 100)),
            _ => Style::new().add_modifier(Modifier::DIM),
        }
    }

    /// The selected row.
    pub fn cursor(self) -> Style {
        match self.colors {
            Colors::True => Style::new().bg(Color::Rgb(36, 56, 50)),
            _ => Style::new().add_modifier(Modifier::REVERSED),
        }
    }

    /// The selected tab.
    pub fn active(self) -> Style {
        match self.colors {
            Colors::True => Style::new()
                .fg(Color::Rgb(16, 28, 22))
                .bg(Color::Rgb(104, 211, 145))
                .add_modifier(Modifier::BOLD),
            Colors::Basic => Style::new()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD | Modifier::REVERSED),
            Colors::None => Style::new().add_modifier(Modifier::BOLD | Modifier::REVERSED),
        }
    }

    /// A short word that stands out.
    pub fn badge(self, text: &str, tone: Tone) -> Span<'static> {
        match self.colors {
            Colors::True => {
                let (r, g, b) = tone.rgb();
                let dark = |c: u8| c / 5 + 14;
                Span::styled(
                    format!(" {text} "),
                    Style::new()
                        .fg(Color::Rgb(r, g, b))
                        .bg(Color::Rgb(dark(r), dark(g), dark(b))),
                )
            }
            _ => Span::styled(format!("[{text}]"), self.tone(tone)),
        }
    }

    /// The colour of the tile for `name`, always the same one.
    pub fn tile(self, name: &str) -> Color {
        let hash = name
            .bytes()
            .fold(5381usize, |h, b| h.wrapping_mul(33) ^ usize::from(b));
        match self.colors {
            Colors::None => Color::Reset,
            Colors::Basic => BASIC_TILES[hash % BASIC_TILES.len()],
            Colors::True => {
                let (r, g, b) = TILES[hash % TILES.len()];
                Color::Rgb(r, g, b)
            }
        }
    }
}
