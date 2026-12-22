use musutils::types::Status;

pub fn warn_if_invalid_config() {
    if !musutils::fs::config::config_path("rml", "paths.json").exists() {
        return;
    }
    if let Err(e) = rmlib::core::config::check_config() {
        eprintln!(
            "{}: config is invalid ({}); continuing anyway",
            Status::Warn.for_stderr(),
            e
        );
    }
}
