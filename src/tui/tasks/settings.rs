//! Read and write directory and appearance settings.

use rmlib::core::cancellation::CancellationToken;
use rmlib::core::config::{
    DEFAULT_PATHS_CONFIG, PATH_KEYS, Paths, configured_instances_path, configured_servers_path,
    path_overrides, set_path,
};
use rmlib::core::dir_size::{DataDir, DirSize, data_dirs, dir_size};

use super::super::app::{Outcome, SettingRow, Switches};
use super::super::background::BackgroundEffect;
use super::super::text::sanitize;
use super::error;
use super::library::short;

pub fn rows() -> Outcome<Vec<SettingRow>> {
    let stored = Paths::configured().map_err(error)?;
    let instances = configured_instances_path().map_err(error)?;
    let servers = configured_servers_path().map_err(error)?;
    let over = path_overrides();
    let mut rows: Vec<SettingRow> = PATH_KEYS
        .into_iter()
        .map(|key| {
            let (configured, given, about) = match key {
                "versions_path" => (&stored.versions, &over.versions, "Minecraft versions"),
                "assets_path" => (&stored.assets, &over.assets, "Sounds and textures"),
                "libs_path" => (&stored.libs, &over.libs, "Libraries of the game"),
                "auth_path" => (&stored.auth, &over.auth, "Saved accounts"),
                "runtime_path" => (&stored.runtime, &over.runtime, "Java runtimes"),
                "servers_path" => (&servers, &over.servers, "Your own servers"),
                _ => (&instances, &over.instances, "Instances"),
            };
            let path = given
                .clone()
                .unwrap_or_else(|| musutils::fs::expand(configured));
            SettingRow {
                key,
                about,
                configured: sanitize(configured),
                effective: sanitize(&match given {
                    Some(path) => path.display().to_string(),
                    None => short(&path),
                }),
                default: DEFAULT_PATHS_CONFIG[key]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                overridden: given.is_some(),
                exists: path.is_dir(),
                writable: path
                    .ancestors()
                    .find(|dir| dir.exists())
                    .is_some_and(|dir| dir.is_dir() && tempfile::tempfile_in(dir).is_ok()),
            }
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

/// Counts one data directory after the other and answers with each.
pub fn sizes(cancel: &CancellationToken, mut found: impl FnMut(Outcome<(&'static str, DirSize)>)) {
    let dirs = match data_dirs() {
        Ok(dirs) => dirs,
        Err(e) => return found(Err(error(e))),
    };
    for (kind, dir) in dirs {
        let key = match kind {
            DataDir::Versions => "versions_path",
            DataDir::Assets => "assets_path",
            DataDir::Libraries => "libs_path",
            DataDir::Runtimes => "runtime_path",
            DataDir::Instances => "instances_path",
            DataDir::Servers => "servers_path",
            _ => continue,
        };
        let Some(size) = dir_size(&dir, cancel) else {
            return;
        };
        found(Ok((key, size)));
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
    let path = musutils::fs::config::config_path("rml", "tui.json");
    let config = std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    switches_of(&config.unwrap_or_default())
}

pub fn save_switch(key: &str, on: bool) -> Outcome<String> {
    let (stored, value) = match key {
        "images" => ("no_images", !on),
        _ => ("offline", on),
    };
    update_tui_config(|config| config[stored] = serde_json::json!(value))?;
    let state = if on { "on" } else { "off" };
    Ok(format!("{key} saved: {state}"))
}

pub fn save_theme(name: &str) -> Outcome<String> {
    update_tui_config(|value| {
        value["theme"] = serde_json::json!(name);
        if let Some(object) = value.as_object_mut() {
            object.remove("palette");
        }
    })?;
    Ok(format!("theme saved: {name}"))
}

pub fn save_background(effect: BackgroundEffect) -> Outcome<String> {
    update_tui_config(|value| {
        value["background_effect"] = serde_json::json!(effect.id());
        value["background_effects"] = serde_json::json!(effect != BackgroundEffect::Off);
    })?;
    Ok(format!("background effect saved: {}", effect.name()))
}

fn update_tui_config(update: impl FnOnce(&mut serde_json::Value)) -> Outcome<()> {
    let path = musutils::fs::config::config_path("rml", "tui.json");
    let mut value: serde_json::Value = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .filter(serde_json::Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    update(&mut value);
    let text = serde_json::to_vec_pretty(&value).map_err(error)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(error)?;
    }
    musutils::fs::write_atomic(path, text).map_err(error)
}
