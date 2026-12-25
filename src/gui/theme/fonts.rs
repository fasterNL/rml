//! The fonts in the program. Their licence is in `assets/gui/fonts/LICENSES.txt`.

use iced::font::{Family, Weight};

use crate::gui::prefs;

macro_rules! files {
    ($($name:literal),+ $(,)?) => {
        pub const FILES: &[&[u8]] = &[
            $(include_bytes!(concat!("../../../assets/gui/fonts/", $name, ".ttf"))),+
        ];
    };
}

files!(
    "adwaita-sans-400",
    "adwaita-sans-500",
    "adwaita-sans-600",
    "manrope-400",
    "manrope-500",
    "manrope-600",
    "jetbrains-mono-400",
    "jetbrains-mono-500",
    "jetbrains-mono-600",
);

const MONO: &str = "JetBrains Mono";

#[derive(Clone, Copy, Debug)]
pub struct Fonts {
    pub kind: prefs::Font,
    pub normal: iced::Font,
    pub medium: iced::Font,
    pub bold: iced::Font,
    pub mono: iced::Font,
}

impl Fonts {
    pub fn of(kind: prefs::Font) -> Self {
        let family = match kind {
            prefs::Font::Inter => Family::Name("Adwaita Sans"),
            prefs::Font::Manrope => Family::Name("Manrope"),
            prefs::Font::Mono => Family::Name(MONO),
            prefs::Font::System => Family::SansSerif,
        };
        let font = |weight| iced::Font {
            family,
            weight,
            ..iced::Font::DEFAULT
        };
        Self {
            kind,
            normal: font(Weight::Normal),
            medium: font(Weight::Medium),
            bold: font(Weight::Semibold),
            mono: iced::Font::with_name(MONO),
        }
    }
}
