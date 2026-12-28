//! `rml instance snapshot`, `snapshots`, `snapshot-delete` and `rollback`.

pub(crate) use crate::cli::date::date;
use crate::cli::text::sanitize;
use std::io::{IsTerminal, Write};

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::instances::{Change, SnapshotEvent, SnapshotInfo, SnapshotKind, Snapshots};

#[derive(Args, Debug)]
pub struct SnapshotArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(short, long, help = "Note shown in the list")]
    pub message: Option<String>,
}

#[derive(Args, Debug)]
pub struct SnapshotsArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct RollbackArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(help = "Snapshot to restore (default: the newest one)")]
    pub id: Option<u64>,

    #[arg(short, long, help = "Do not ask for confirmation")]
    pub yes: bool,
}

#[derive(Args, Debug)]
pub struct DeleteSnapshotArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(help = "Snapshot to delete")]
    pub id: u64,
}

/// Exits unless `yes` or the user agrees at a terminal.
pub fn confirm(question: &str, yes: bool) {
    ask(question, yes).unwrap_or_else(|e| crate::cli::fail(e))
}

/// Fails unless `yes` or the user agrees at a terminal.
pub fn ask(question: &str, yes: bool) -> Result<(), &'static str> {
    if yes {
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        return Err("not a terminal: pass --yes to proceed");
    }
    eprint!("{question} [y/N] ");
    let _ = std::io::stderr().flush();
    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer).is_err()
        || !matches!(answer.trim(), "y" | "Y" | "yes")
    {
        return Err("nothing was changed");
    }
    Ok(())
}

pub fn report(event: SnapshotEvent) {
    match event {
        SnapshotEvent::Recovered(id) => eprintln!(
            "{}: an interrupted change was undone: restored snapshot {id}",
            Status::Warn.for_stderr()
        ),
        SnapshotEvent::LinkNotFollowed(path) => eprintln!(
            "{}: {} is a symbolic link; only the link is saved",
            Status::Warn.for_stderr(),
            sanitize(&path)
        ),
        _ => {}
    }
}

fn open(name: &str) -> Snapshots {
    super::instances()
        .snapshots(name)
        .unwrap_or_else(|e| crate::cli::fail(e))
}

fn line(s: &SnapshotInfo) -> String {
    let kind = match s.kind {
        SnapshotKind::Manual => "manual",
        SnapshotKind::Auto => "auto",
    };
    format!(
        "{}\t{} UTC\t{kind}\t{} files\t{:.1} MiB\t{}",
        s.id,
        date(s.created),
        s.files,
        s.bytes as f64 / 1_048_576.0,
        sanitize(&s.message.as_deref().unwrap_or("").replace('\n', " "))
    )
}

pub fn create(args: SnapshotArgs) {
    let snapshot = open(&args.name)
        .create(args.message.as_deref(), report)
        .unwrap_or_else(|e| crate::cli::fail(e));
    println!(
        "{}: snapshot {} of '{}' ({} files)",
        Status::Ok.as_colored_str(),
        snapshot.id,
        args.name,
        snapshot.files
    );
}

pub fn list(args: SnapshotsArgs) {
    let snapshots = open(&args.name);
    let all = snapshots.list().unwrap_or_else(|e| crate::cli::fail(e));
    if snapshots.pending() {
        eprintln!(
            "{}: a change did not finish; `rml instance rollback {}` undoes it",
            Status::Warn.for_stderr(),
            args.name
        );
    }
    if args.json {
        match serde_json::to_string(&all) {
            Ok(text) => println!("{text}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }
    if all.is_empty() {
        eprintln!("no snapshots of '{}'", args.name);
    }
    for snapshot in &all {
        println!("{}", line(snapshot));
    }
}

pub fn delete(args: DeleteSnapshotArgs) {
    if let Err(e) = open(&args.name).delete(args.id, report) {
        crate::cli::fail(e);
    }
    println!(
        "{}: deleted snapshot {} of '{}'",
        Status::Ok.as_colored_str(),
        args.id,
        args.name
    );
}

pub fn rollback(args: RollbackArgs) {
    let snapshots = open(&args.name);
    if snapshots.pending() {
        snapshots
            .recover(report)
            .unwrap_or_else(|e| crate::cli::fail(e));
        // Without an id, undoing the interrupted change is all that was asked
        if args.id.is_none() {
            return;
        }
    }
    let plan = snapshots
        .plan_rollback(args.id)
        .unwrap_or_else(|e| crate::cli::fail(e));
    let id = plan.target.id;
    if plan.changes.is_empty() {
        println!("'{}' already matches snapshot {id}", args.name);
        return;
    }
    eprintln!("{}", line(&plan.target));
    for change in &plan.changes {
        match change {
            Change::Add(path) => eprintln!("  restore  {}", sanitize(path)),
            Change::Replace(path) => eprintln!("  replace  {}", sanitize(path)),
            Change::Remove(path) => eprintln!("  remove   {}", sanitize(path)),
        }
    }
    confirm(
        &format!("Roll '{}' back to snapshot {id}?", args.name),
        args.yes,
    );
    let done = snapshots
        .rollback(id, report)
        .unwrap_or_else(|e| crate::cli::fail(e));
    match done.previous {
        Some(previous) => println!(
            "{}: restored snapshot {id}; the state before is snapshot {previous}",
            Status::Ok.as_colored_str()
        ),
        None => println!("'{}' already matches snapshot {id}", args.name),
    }
}
