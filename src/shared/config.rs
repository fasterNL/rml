//! The files of the interfaces in the configuration directory of rml.

use serde_json::{Value, json};

use super::{Outcome, error};

/// The object in `file`, empty if there is none or it cannot be read.
pub fn read(file: &str) -> Value {
    let path = musutils::fs::config::config_path("rml", file);
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

/// Changes the object in `file` and leaves the rest of it as it is.
pub fn update(file: &str, change: impl FnOnce(&mut Value)) -> Outcome<()> {
    let mut value = read(file);
    change(&mut value);
    let path = musutils::fs::config::config_path("rml", file);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(error)?;
    }
    let text = serde_json::to_vec_pretty(&value).map_err(error)?;
    musutils::fs::write_atomic(path, text).map_err(error)
}
