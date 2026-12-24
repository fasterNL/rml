//! Bundled theme data and installation for `rml init`.

pub const DEFAULTS: &[(&str, &str)] = &[
    ("meadow.json", include_str!("../assets/themes/meadow.json")),
    ("ember.json", include_str!("../assets/themes/ember.json")),
    (
        "amethyst.json",
        include_str!("../assets/themes/amethyst.json"),
    ),
];

pub fn install(force: bool) -> std::io::Result<()> {
    let dir = musutils::fs::config::config_dir("rml").join("themes");
    std::fs::create_dir_all(&dir)?;
    for (name, contents) in DEFAULTS {
        let path = dir.join(name);
        if force || !path.exists() {
            std::fs::write(path, contents)?;
        }
    }
    Ok(())
}
