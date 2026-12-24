//! Logs and crash reports of a game directory.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use rmlib::extra::instances::crash::{CrashContext, inspect};

use super::super::app::{LogSource, Outcome, Stamp, Target, TargetKind};
use super::super::text::{clean, clean_lines};
use super::{error, file_name};

/// How much of the end of a log is shown.
const LOG_TAIL: u64 = 1024 * 1024;

type Tail = Option<(Vec<String>, Option<Stamp>)>;

fn newest_report(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir.join("crash-reports"))
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "txt"))
        .max_by_key(|path| path.metadata().and_then(|m| m.modified()).ok())
}

/// The last lines of a log, or `None` if it is as `known`.
pub fn load(dir: &Path, source: LogSource, known: Option<Stamp>) -> Outcome<Tail> {
    let logs = dir.join("logs");
    match source {
        LogSource::Launcher => read_tail(&logs.join("rml-latest.log"), known),
        LogSource::Game => read_tail(&logs.join("latest.log"), known),
        LogSource::Report => match newest_report(dir) {
            Some(path) => read_tail(&path, known),
            None => Ok(Some((vec!["no crash report: good".into()], None))),
        },
    }
}

pub fn read_tail(path: &Path, known: Option<Stamp>) -> Outcome<Tail> {
    // Never a pipe or a device: reading it could block
    let metadata = match std::fs::metadata(path) {
        Ok(m) if m.is_file() => m,
        _ => {
            let missing = format!("no {} yet", file_name(path));
            return Ok(Some((vec![missing], None)));
        }
    };
    let stamp = metadata.modified().ok().map(|time| (metadata.len(), time));
    if stamp.is_some() && stamp == known {
        return Ok(None);
    }
    let mut file = std::fs::File::open(path).map_err(error)?;
    let start = metadata.len().saturating_sub(LOG_TAIL);
    file.seek(SeekFrom::Start(start)).map_err(error)?;
    let mut bytes = Vec::new();
    file.take(LOG_TAIL).read_to_end(&mut bytes).map_err(error)?;
    let mut text = &bytes[..];
    // The first line is cut off
    if start > 0
        && let Some(end) = text.iter().position(|&b| b == b'\n')
    {
        text = &text[end + 1..];
    }
    Ok(Some((clean_lines(&String::from_utf8_lossy(text)), stamp)))
}

pub fn crash(target: &Target) -> Outcome<Vec<String>> {
    let mut context = CrashContext::default();
    if target.kind == TargetKind::Instance {
        context.instance = Some(target.name.clone());
    }
    context.minecraft.clone_from(&target.version);
    context.loader = target.loader.map(str::to_string);
    context.game_dir = Some(target.dir.clone());
    let report = inspect(&target.dir, &context).map_err(error)?;
    if report.sources.is_empty() {
        return Ok(vec!["No log or crash report: start the game first.".into()]);
    }
    let mut lines: Vec<String> = report
        .sources
        .iter()
        .map(|p| format!("read: {}", p.display()))
        .collect();
    let analysis = &report.analysis;
    if analysis.is_unknown() {
        lines.push(String::new());
        lines.push("The cause is unknown (or the game did not crash).".into());
        lines.extend(analysis.exceptions.iter().map(|e| format!("  {e}")));
        if !analysis.suspected_mods.is_empty() {
            lines.push(format!(
                "mods in the stack trace (not necessarily at fault): {}",
                analysis.suspected_mods.join(", ")
            ));
        }
        if !analysis.findings.is_empty() {
            lines.push("hints that may be unrelated:".into());
        }
    }
    for finding in &analysis.findings {
        lines.push(String::new());
        lines.push(format!(
            "{} (confidence: {})",
            finding.cause.title(),
            finding.confidence.as_str()
        ));
        lines.push(format!("  {}", finding.summary));
        lines.push(format!("  evidence: {}", finding.evidence));
        if !finding.mods.is_empty() {
            lines.push(format!("  mods: {}", finding.mods.join(", ")));
        }
        lines.push(format!("  fix: {}", finding.fix));
        if let Some(command) = &finding.command {
            lines.push(format!("  run: {command}"));
        }
    }
    Ok(lines.iter().map(|line| clean(line)).collect())
}
