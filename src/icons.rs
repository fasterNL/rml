//! Bundled icons and installation for `rml init`.

pub const DEFAULTS: &[(&str, &[u8])] = &[
    ("unknown.png", include_bytes!("../assets/icons/unknown.png")),
    ("grass.png", include_bytes!("../assets/icons/grass.png")),
    ("chest.png", include_bytes!("../assets/icons/chest.png")),
    ("sword.png", include_bytes!("../assets/icons/sword.png")),
    ("server.png", include_bytes!("../assets/icons/server.png")),
];

pub fn install(force: bool) -> std::io::Result<()> {
    let dir = rmlib::core::icons::icons_dir();
    std::fs::create_dir_all(&dir)?;
    for (name, contents) in DEFAULTS {
        let path = dir.join(name);
        // A link is replaced, never written through
        if force || path.symlink_metadata().is_err() {
            musutils::fs::write_atomic(path, contents)?;
        }
    }
    Ok(())
}

/// Ends with an error for a name that has no icon, before anything is changed.
#[cfg(feature = "instances")]
pub fn check(name: &str) {
    use rmlib::core::icons;
    if icons::find(name).is_none() {
        crate::cli::fail(format!(
            "no icon {name:?} in {}; `rml init` installs the standard ones",
            icons::icons_dir().display()
        ));
    }
}
