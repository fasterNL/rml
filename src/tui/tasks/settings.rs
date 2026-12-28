//! Read and write directory and appearance settings.

use rmlib::core::config::set_path;

use super::super::app::{Outcome, SettingRow, Switches};
use super::super::background::BackgroundEffect;
use super::super::text::sanitize;
use super::error;
use crate::shared::config;
use crate::shared::library::short;
use crate::shared::setup;
pub use crate::shared::setup::sizes;

pub fn rows() -> Outcome<Vec<SettingRow>> {
    let mut rows: Vec<SettingRow> = setup::directories()?
        .into_iter()
        .map(|one| SettingRow {
            key: one.key,
            about: match one.key {
                "versions_path" => "Minecraft versions",
                "assets_path" => "Sounds and textures",
                "libs_path" => "Libraries of the game",
                "auth_path" => "Saved accounts",
                "runtime_path" => "Java runtimes",
                "servers_path" => "Your own servers",
                _ => "Instances",
            },
            configured: sanitize(&one.configured),
            effective: sanitize(&if one.overridden {
                one.path.display().to_string()
            } else {
                short(&one.path)
            }),
            default: one.default,
            overridden: one.overridden,
            exists: one.exists,
            writable: one.writable,
        })
        .collect();
    let stored = stored_switches();
    for (key, about, on, default) in [
        ("offline", "Offline mode", stored.offline, "off"),
        ("images", "Icons and images", !stored.no_images, "on"),
    ] {
        let value = if on { "on" } else { "off" };
        rows.push(SettingRow {
            key,
            about,
            configured: value.into(),
            effective: value.into(),
            default: default.into(),
            overridden: false,
            exists: true,
            writable: true,
        });
    }
    #[cfg(feature = "discord")]
    rows.push(discord_row());
    rows.push(SettingRow {
        key: "theme",
        about: "Launcher theme",
        configured: "theme files in rml/themes".into(),
        effective: "choose a theme".into(),
        default: "Meadow".into(),
        overridden: false,
        exists: true,
        writable: true,
    });
    rows.push(SettingRow {
        key: "background_effect",
        about: "Background effect",
        exists: true,
        writable: true,
        ..SettingRow::default()
    });
    Ok(rows)
}

#[cfg(feature = "discord")]
fn discord_row() -> SettingRow {
    use crate::shared::discord::{Settings, obstacles};

    let settings = Settings::read();
    let value = if settings.enabled { "on" } else { "off" };
    let effective = match obstacles(&settings).first() {
        Some(obstacle) if settings.enabled => format!("on, but {obstacle}"),
        _ => value.to_string(),
    };
    SettingRow {
        key: "discord",
        about: "Discord activity",
        configured: value.into(),
        effective,
        default: "off".into(),
        overridden: false,
        exists: true,
        writable: true,
    }
}

pub fn set(key: &str, value: Option<&str>) -> Outcome<String> {
    // As `rml config set`: a relative path would depend on where rml is started
    let value = value.map(|v| {
        if v.starts_with('~') || v.starts_with('/') {
            v.to_string()
        } else {
            let path = super::super::args::absolute(v.into());
            path.to_string_lossy().into_owned()
        }
    });
    set_path(key, value.as_deref()).map_err(error)?;
    Ok(match value {
        Some(value) => format!("saved {key} = {}", sanitize(&value)),
        None => format!("{key} is the default again"),
    })
}

/// A file without these keys, or none, leaves both off.
pub fn switches_of(config: &serde_json::Value) -> Switches {
    let on = |key: &str| config[key].as_bool().unwrap_or(false);
    Switches {
        offline: on("offline"),
        no_images: on("no_images"),
    }
}

pub fn stored_switches() -> Switches {
    switches_of(&config::read("tui.json"))
}

pub fn save_switch(key: &str, on: bool) -> Outcome<String> {
    let (stored, value) = match key {
        "images" => ("no_images", !on),
        _ => ("offline", on),
    };
    config::update("tui.json", |config| {
        config[stored] = serde_json::json!(value)
    })?;
    let state = if on { "on" } else { "off" };
    Ok(format!("{key} saved: {state}"))
}

pub fn save_theme(name: &str) -> Outcome<String> {
    config::update("tui.json", |value| {
        value["theme"] = serde_json::json!(name);
        if let Some(object) = value.as_object_mut() {
            object.remove("palette");
        }
    })?;
    Ok(format!("theme saved: {name}"))
}

pub fn save_background(effect: BackgroundEffect) -> Outcome<String> {
    config::update("tui.json", |value| {
        value["background_effect"] = serde_json::json!(effect.id());
        value["background_effects"] = serde_json::json!(effect != BackgroundEffect::Off);
    })?;
    Ok(format!("background effect saved: {}", effect.name()))
}
