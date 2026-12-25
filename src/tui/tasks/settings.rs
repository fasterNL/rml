//! Read and write directory and appearance settings.

use rmlib::core::config::{
    DEFAULT_PATHS_CONFIG, PATH_KEYS, Paths, configured_instances_path, configured_servers_path,
    path_overrides, set_path,
};

use super::super::app::{Outcome, SettingRow};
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
