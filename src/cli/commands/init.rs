pub fn handle(force: bool) {
    if let Err(e) = rmlib::core::config::init(force) {
        crate::cli::fail(e)
    }
    println!(
        "Configuration saved to {}",
        musutils::fs::config::config_path("rml", "paths.json").display()
    );
}
