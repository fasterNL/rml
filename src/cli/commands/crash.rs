use std::path::PathBuf;

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::instances::Instance;
use rmlib::extra::instances::crash::{
    CrashContext, CrashReport, Finding, inspect, inspect_file, mask,
};

use crate::cli::text::{printable, sanitize};

#[derive(Args, Debug)]
pub struct CrashArgs {
    #[arg(
        help = "Instance to look at (default: the current or default game directory)",
        conflicts_with = "game_path",
        add = ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance: Option<String>,

    #[arg(
        long,
        value_name = "PATH",
        help = "Analyse this log or crash report only"
    )]
    pub file: Option<PathBuf>,

    #[arg(long, value_name = "DIR", help = "Game directory to look at")]
    pub game_path: Option<PathBuf>,

    #[cfg(feature = "server")]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["instance", "file", "game_path"],
        help = "Say why this server of yours crashed",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub server: Option<String>,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

/// `--game-path`, else the current directory if it has `rml.json`, else `~/.minecraft`.
fn game_directory(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = explicit {
        return musutils::fs::expand(dir);
    }
    match std::env::current_dir() {
        Ok(cwd) if rmlib::extra::profiles::instance_default_path(&cwd).is_file() => cwd,
        _ => musutils::fs::expand("~/.minecraft"),
    }
}

fn shown(path: &std::path::Path) -> String {
    mask(&path.to_string_lossy())
}

#[cfg(feature = "server")]
fn server(name: &str, json: bool) {
    use rmlib::extra::server::{ServerState, Servers};
    let fail = |e: rmlib::extra::server::ServerError| -> ! { crate::cli::fail(e) };
    let servers = Servers::load().unwrap_or_else(|e| fail(e));
    let report = servers.crash_report(name).unwrap_or_else(|e| fail(e));
    // A server that ran well may still log errors of its plugins
    if servers
        .status(name)
        .is_ok_and(|s| s.state != ServerState::Crashed)
    {
        eprintln!(
            "{}: the server did not crash: this is what its last run logged",
            Status::Warn.for_stderr()
        );
    }
    if report.sources.is_empty() {
        crate::cli::fail("the server has no log or crash report yet: start it first");
    }
    if json {
        print_json(&report);
    } else {
        print(&report);
    }
}

pub fn handle(args: CrashArgs) {
    #[cfg(feature = "server")]
    if let Some(name) = &args.server {
        return server(name, args.json);
    }
    let mut context = CrashContext::default();
    let instance: Option<Instance> = args.instance.as_ref().map(|name| {
        super::instance::instances()
            .get(name)
            .unwrap_or_else(|e| crate::cli::fail(e))
    });
    let game_dir = match &instance {
        Some(instance) => {
            context.instance = Some(instance.name.clone());
            context.minecraft = instance.config.version_id.clone();
            context.loader = instance.loader().map(|(loader, _)| loader.id().into());
            instance.dir.clone()
        }
        None => game_directory(args.game_path),
    };
    context.game_dir = Some(game_dir.clone());

    let report = match &args.file {
        Some(file) => inspect_file(&musutils::fs::expand(file), &context)
            .unwrap_or_else(|e| crate::cli::fail(format!("{}: {e}", shown(file)))),
        None => {
            let report = inspect(&game_dir, &context).unwrap_or_else(|e| crate::cli::fail(e));
            if report.sources.is_empty() {
                crate::cli::fail(format!(
                    "no log or crash report in {}: start the game first or pass --file",
                    shown(&game_dir)
                ));
            }
            report
        }
    };
    if args.json {
        print_json(&report);
    } else {
        print(&report);
    }
}

fn finding_json(finding: &Finding) -> serde_json::Value {
    serde_json::json!({
        "cause": finding.cause,
        "confidence": finding.confidence,
        "summary": finding.summary,
        "evidence": finding.evidence,
        "mods": finding.mods,
        "fix": finding.fix,
        "command": finding.command,
        "file": finding.source.as_deref().map(shown),
    })
}

fn print_json(report: &CrashReport) {
    let analysis = &report.analysis;
    println!(
        "{}",
        serde_json::json!({
            "unknown": analysis.is_unknown(),
            "findings": analysis.findings.iter().map(finding_json).collect::<Vec<_>>(),
            "exceptions": analysis.exceptions,
            "suspected_mods": analysis.suspected_mods,
            "files": report.sources.iter().map(|p| shown(p)).collect::<Vec<_>>(),
            "older_reports": report.older.iter().map(|p| shown(p)).collect::<Vec<_>>(),
        })
    );
}

fn print(report: &CrashReport) {
    let analysis = &report.analysis;
    for path in &report.sources {
        println!("read: {}", printable(shown(path)));
    }
    for path in &report.older {
        println!(
            "left out, older than the last run: {}",
            printable(shown(path))
        );
    }
    if analysis.is_unknown() {
        println!("\n{}: the cause is unknown", Status::Warn.as_colored_str());
        if !analysis.exceptions.is_empty() {
            println!("key lines:");
            for line in &analysis.exceptions {
                println!("  {}", sanitize(line));
            }
        }
        if !analysis.suspected_mods.is_empty() {
            println!(
                "mods in the stack trace (not necessarily at fault): {}",
                sanitize(&analysis.suspected_mods.join(", "))
            );
        }
        if !analysis.findings.is_empty() {
            println!("\nhints that may be unrelated:");
        }
    }
    for finding in &analysis.findings {
        println!(
            "\n{} (confidence: {})",
            finding.cause.title(),
            finding.confidence.as_str()
        );
        println!("  {}", sanitize(&finding.summary));
        println!("  evidence: {}", sanitize(&finding.evidence));
        if !finding.mods.is_empty() {
            println!("  mods: {}", sanitize(&finding.mods.join(", ")));
        }
        println!("  fix: {}", sanitize(&finding.fix));
        if let Some(command) = &finding.command {
            println!("  run: {}", sanitize(command));
        }
    }
}
