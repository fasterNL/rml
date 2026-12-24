//! `rml resman <mods|resourcepacks|shaders> upgrade`.

use std::io::IsTerminal;

use clap::{Args, ValueEnum};
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::instances::{UpgradeEvent, UpgradeKind, UpgradeOptions, UpgradePlan};
use rmlib::extra::modrinth::VersionType;
use serde_json::json;

use crate::cli::commands::instance::snapshot::{confirm, report};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Channel {
    Release,
    Beta,
    Alpha,
}

#[derive(Args, Debug, Clone)]
pub struct UpgradeArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub instance: String,

    #[arg(
        value_name = "FILE",
        required_unless_present_any = ["all", "check"],
        help = "Names of the files to upgrade, without their folder"
    )]
    pub files: Vec<String>,

    #[arg(long, conflicts_with = "files", help = "Upgrade every file")]
    pub all: bool,

    #[arg(long, help = "Only print the plan")]
    pub check: bool,

    #[arg(short, long, help = "Do not ask for confirmation")]
    pub yes: bool,

    #[arg(
        long,
        value_enum,
        default_value = "release",
        help = "Least stable releases to take"
    )]
    pub channel: Channel,

    #[arg(
        long,
        help = "Proceed despite incompatibilities and unmet dependencies"
    )]
    pub allow_incompatible: bool,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

fn lines(plan: &UpgradePlan) -> Vec<String> {
    let mut out = vec![plan.target()];
    for m in &plan.upgrades {
        out.push(format!(
            "  upgrade  {} ({}) -> {} ({})",
            m.file, m.from_version, m.new_file, m.to_version
        ));
    }
    for m in &plan.added {
        out.push(format!(
            "  add      {} ({}), required by {}",
            m.file, m.version, m.needed_by
        ));
    }
    for file in &plan.unknown {
        out.push(format!("  unknown  {file}, left alone"));
    }
    for m in &plan.skipped {
        out.push(format!("  kept     {}: {}", m.file, m.reason));
    }
    for m in &plan.other_loaders {
        out.push(format!("  left out {m}"));
    }
    for problem in &plan.problems {
        out.push(format!("  problem  {problem}"));
    }
    out.push(format!("{} up to date", plan.up_to_date.len()));
    out
}

fn to_json(plan: &UpgradePlan, applied: bool, snapshot: Option<u64>) -> serde_json::Value {
    json!({
        "instance": plan.instance,
        "game_version": plan.game_version,
        "loader": plan.loader,
        "upgrades": plan.upgrades.iter().map(|m| json!({
            "file": m.file, "new_file": m.new_file, "enabled": m.enabled,
            "project_id": m.project_id, "from": m.from_version, "to": m.to_version,
        })).collect::<Vec<_>>(),
        "added": plan.added.iter().map(|m| json!({
            "file": m.file, "project_id": m.project_id, "version": m.version,
            "needed_by": m.needed_by,
        })).collect::<Vec<_>>(),
        "unknown": plan.unknown,
        "up_to_date": plan.up_to_date,
        "kept": plan.skipped.iter()
            .map(|m| json!({"file": m.file, "reason": m.reason}))
            .collect::<Vec<_>>(),
        "other_loaders": plan.other_loaders.iter().map(|m| json!({
            "file": m.file, "project_id": m.project_id, "title": m.title, "loaders": m.loaders,
        })).collect::<Vec<_>>(),
        "problems": plan.problems.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "applied": applied,
        "snapshot": snapshot,
    })
}

pub async fn handle(args: UpgradeArgs, kind: UpgradeKind) {
    let instances = crate::cli::commands::instance::instances();
    let mut options = UpgradeOptions::default();
    options.kind = kind;
    options.files = args.files;
    options.channel = match args.channel {
        Channel::Release => VersionType::Release,
        Channel::Beta => VersionType::Beta,
        Channel::Alpha => VersionType::Alpha,
    };
    if !args.check {
        instances
            .snapshots(&args.instance)
            .and_then(|s| s.recover(report))
            .unwrap_or_else(|e| crate::cli::fail(e));
    }
    let plan = instances
        .plan_upgrade(&args.instance, &options)
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));

    let stops =
        args.check || plan.is_empty() || (!plan.problems.is_empty() && !args.allow_incompatible);
    if !args.json {
        println!("{}", lines(&plan).join("\n"));
    } else if stops {
        println!("{}", to_json(&plan, false, None));
    } else if !args.yes {
        // Standard output is for the JSON result; the question needs the plan
        eprintln!("{}", lines(&plan).join("\n"));
    }
    if args.check || plan.is_empty() {
        return;
    }
    if stops {
        crate::cli::fail("blocked by the problems above; --allow-incompatible overrides");
    }
    confirm("Apply these changes?", args.yes);

    let show_progress = std::io::stderr().is_terminal();
    let result = instances
        .apply_upgrade(&plan, args.allow_incompatible, |event| match event {
            UpgradeEvent::Downloading { file, done, total } if show_progress => {
                eprintln!(
                    "{}: downloading {}/{total}: {file}",
                    Status::Task.for_stderr(),
                    done + 1
                )
            }
            UpgradeEvent::Snapshot(event) => report(event),
            _ => {}
        })
        .await;
    match result {
        Ok(done) if args.json => println!("{}", to_json(&plan, true, done.snapshot)),
        Ok(done) => println!(
            "{}: upgraded {}, added {}{}",
            Status::Ok.as_colored_str(),
            done.upgraded,
            done.added,
            done.snapshot
                .map(|id| format!("; `rml instance rollback {} {id}` undoes it", plan.instance))
                .unwrap_or_default()
        ),
        Err(e) => crate::cli::fail(e),
    }
}
