//! The API key: that of the user, else the one built into the program.

use rmlib::extra::curseforge::{CurseForge, KEY_VARIABLE};

/// Set for the build by the publisher of a release; anyone can read it out of the program.
const BUILT_IN: Option<&str> = option_env!("RML_CURSEFORGE_KEY");

pub const MISSING: &str = "CurseForge needs an API key: get one at https://console.curseforge.com and set the variable CURSEFORGE_API_KEY to it";

pub fn find() -> Result<Option<CurseForge>, String> {
    let is_key = |key: &String| !key.trim().is_empty();
    let own = std::env::var(KEY_VARIABLE).ok().filter(is_key);
    let key = own.or_else(|| BUILT_IN.map(str::to_string).filter(is_key));
    let client = key.map(|key| CurseForge::new(&key)).transpose();
    client.map_err(|e| format!("{KEY_VARIABLE}: {e}"))
}

pub fn client() -> Result<CurseForge, String> {
    find()?.ok_or_else(|| MISSING.to_string())
}

/// For commands that work without CurseForge as well.
#[cfg(feature = "instances")]
pub fn optional() -> Option<CurseForge> {
    find().unwrap_or_else(|e| {
        eprintln!("{}: {e}", musutils::types::Status::Warn.for_stderr());
        None
    })
}
