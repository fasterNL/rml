pub fn handle(force: bool) {
    if let Err(e) = rmlib::core::config::init(force) {
        crate::cli::fail(e)
    }
    if let Err(e) = crate::themes::install(force) {
        crate::cli::fail(e)
    }
    if let Err(e) = crate::icons::install(force) {
        crate::cli::fail(e)
    }
    println!(
        "Configuration saved to {} (themes: {}, icons: {})",
        musutils::fs::config::config_path("rml", "paths.json").display(),
        musutils::fs::config::config_path("rml", "themes").display(),
        rmlib::core::icons::icons_dir().display()
    );
}
