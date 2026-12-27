use musutils::types::Status;

use rmlib::extra::modrinth::dto::InstallResult;

use crate::cli::text::sanitize;

/// Safe to print; descriptions can have several lines.
pub fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    sanitize(&words.join(" "))
}

pub fn print_result(result: &InstallResult, json: bool) {
    if json {
        match serde_json::to_string_pretty(result) {
            Ok(s) => println!("{s}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    println!(
        "{}: installed {} file(s)",
        Status::Ok.as_auto_colored_str(),
        result.installed.len()
    );
    for f in &result.installed {
        let path = f.path.display().to_string();
        println!("- {} ({} bytes)", sanitize(&path), f.bytes);
    }

    for s in &result.skipped {
        eprintln!(
            "{}: skipped required dependency {} ({})",
            Status::Warn.for_stderr(),
            sanitize(&s.project_id),
            s.reason.as_str()
        );
    }
}
