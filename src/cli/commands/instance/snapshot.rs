//! `rml instance snapshot`, `snapshots`, `snapshot-delete` and `rollback`.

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
    if yes {
        return;
    }
    if !std::io::stdin().is_terminal() {
        crate::cli::fail("not a terminal: pass --yes to proceed");
    }
    eprint!("{question} [y/N] ");
    let _ = std::io::stderr().flush();
    let mut answer = String::new();
    if std::io::stdin().read_line(&mut answer).is_err()
        || !matches!(answer.trim(), "y" | "Y" | "yes")
    {
        crate::cli::fail("nothing was changed");
    }
}

pub fn report(event: SnapshotEvent) {
    match event {
        SnapshotEvent::Recovered(id) => eprintln!(
            "{}: an interrupted change was undone: restored snapshot {id}",
            Status::Warn.for_stderr()
        ),
        SnapshotEvent::LinkNotFollowed(path) => eprintln!(
            "{}: {path} is a symbolic link; only the link is saved",
            Status::Warn.for_stderr()
        ),
        _ => {}
    }
}

fn open(name: &str) -> Snapshots {
    super::instances()
        .snapshots(name)
        .unwrap_or_else(|e| crate::cli::fail(e))
}

/// `YYYY-MM-DD HH:MM` in UTC.
pub(crate) fn date(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Civil date from a day number, in eras of 400 years starting in March
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        rest / 3600,
        rest % 3600 / 60
    )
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
        s.message.as_deref().unwrap_or("")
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
            Change::Add(path) => eprintln!("  restore  {path}"),
            Change::Replace(path) => eprintln!("  replace  {path}"),
            Change::Remove(path) => eprintln!("  remove   {path}"),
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
