//! Background choices shared by the settings and the renderer.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackgroundEffect {
    Off,
    #[default]
    Stars,
    EnderRain,
    Fireflies,
    Snow,
}

impl BackgroundEffect {
    pub const ALL: [Self; 5] = [
        Self::Off,
        Self::Stars,
        Self::EnderRain,
        Self::Fireflies,
        Self::Snow,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Stars => "Stars",
            Self::EnderRain => "Ender rain",
            Self::Fireflies => "Fireflies",
            Self::Snow => "Snow",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Stars => "stars",
            Self::EnderRain => "ender-rain",
            Self::Fireflies => "fireflies",
            Self::Snow => "snow",
        }
    }

    pub fn from_config(value: &serde_json::Value) -> Self {
        let id = value["background_effect"].as_str();
        Self::ALL
            .into_iter()
            .find(|effect| Some(effect.id()) == id)
            .unwrap_or_else(|| {
                if value["background_effects"].as_bool() == Some(false) {
                    Self::Off
                } else {
                    Self::default()
                }
            })
    }
}
