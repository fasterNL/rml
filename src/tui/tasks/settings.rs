//! The directories of `paths.json`.

use rmlib::core::config::{
    DEFAULT_PATHS_CONFIG, PATH_KEYS, Paths, configured_instances_path, path_overrides, set_path,
};

use super::super::app::{Outcome, SettingRow};
use super::super::text::sanitize;
use super::error;
use super::library::short;

pub fn rows() -> Outcome<Vec<SettingRow>> {
    let stored = Paths::configured().map_err(error)?;
    let instances = configured_instances_path().map_err(error)?;
    let over = path_overrides();
    Ok(PATH_KEYS
        .into_iter()
        .map(|key| {
            let (configured, given, about) = match key {
                "versions_path" => (&stored.versions, &over.versions, "Minecraft versions"),
                "assets_path" => (&stored.assets, &over.assets, "Sounds and textures"),
                "libs_path" => (&stored.libs, &over.libs, "Libraries of the game"),
                "auth_path" => (&stored.auth, &over.auth, "Saved accounts"),
                "runtime_path" => (&stored.runtime, &over.runtime, "Java runtimes"),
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
        .collect())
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
