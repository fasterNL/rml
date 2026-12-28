use musutils::types::Status;
use rmlib::extra::curseforge::BlockedFile;
use serde::Serialize;

use crate::cli::text::sanitize;

pub fn json(value: &impl Serialize) {
    match serde_json::to_string_pretty(value) {
        Ok(text) => println!("{text}"),
        Err(e) => crate::cli::fail(e),
    }
}

pub fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    sanitize(&words.join(" "))
}

/// Errors can hold what CurseForge or a file said.
pub fn fail(error: impl std::fmt::Display) -> ! {
    let text = error.to_string();
    let lines: Vec<String> = text.lines().map(sanitize).collect();
    crate::cli::fail(lines.join("\n"))
}

pub fn blocked(file: &BlockedFile) -> String {
    let (title, name) = (one_line(&file.title), one_line(&file.file_name));
    format!("  browser  {title} ({name}): {}", sanitize(&file.page))
}

pub fn tell_blocked(files: &[BlockedFile], repeat: &str) {
    if files.is_empty() {
        return;
    }
    eprintln!(
        "{}: only a browser may download these files:",
        Status::Warn.for_stderr()
    );
    for file in files {
        eprintln!("{}", blocked(file));
    }
    eprintln!("get them from these pages, then {repeat}");
}
