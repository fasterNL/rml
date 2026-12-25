//! `rml instance upgrade` and `repair`: the modpack an instance was made from.

use std::io::IsTerminal;
use std::path::PathBuf;

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::instances::{
    Instances, KeptFile, KeptReason, PackEvent, PackPlan, PackRepairOptions, PackUpdateOptions,
};

use super::snapshot::{confirm, report};

#[derive(Args, Debug)]
pub struct UpgradeArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(
        value_name = "ARCHIVE",
        help = "Path to the .mrpack file of the other version",
        add = ArgValueCompleter::new(crate::cli::completion::mrpack_files)
    )]
    pub archive: PathBuf,

    #[arg(
        long,
        value_name = "PATH",
        help = "Take this file from the pack although it was changed or deleted; can be repeated"
    )]
    pub take: Vec<String>,

    #[arg(long, help = "Do not back up the worlds first")]
    pub no_world_backup: bool,

    #[arg(long, help = "Only print the plan")]
    pub check: bool,

    #[arg(short, long, help = "Do not ask for confirmation")]
    pub yes: bool,
}

#[derive(Args, Debug)]
pub struct RepairArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(
        value_name = "PATH",
        help = "Files to bring back, also if they were changed (default: all that are missing)"
    )]
    pub files: Vec<String>,

    #[arg(
        long,
        value_name = "ARCHIVE",
        help = "The .mrpack file of the instance, for files that were inside it",
        add = ArgValueCompleter::new(crate::cli::completion::mrpack_files)
    )]
    pub pack: Option<PathBuf>,

    #[arg(long, help = "Only print the plan")]
    pub check: bool,

    #[arg(short, long, help = "Do not ask for confirmation")]
    pub yes: bool,
}

fn lines(plan: &PackPlan) -> Vec<String> {
    let mut out = Vec::new();
    if plan.from != plan.to {
        out.push(format!(
            "{} {} -> {} {}",
            plan.from.name, plan.from.version, plan.to.name, plan.to.version
        ));
    }
    if let Some(step) = &plan.minecraft {
        out.push(format!("Minecraft {} -> {}", step.from, step.to));
    }
    if let Some(step) = &plan.loader {
        out.push(format!("Mod loader {} -> {}", step.from, step.to));
    }
    // What of the user's goes, said beside the change that takes it
    let mut replaced = plan.replaced.clone();
    let mut yours = |path: &str| match replaced.iter().position(|file| file.path == path) {
        Some(at) => format!(" (yours: {})", replaced.remove(at).reason.as_str()),
        None => String::new(),
    };
    for update in &plan.updated {
        let mut line = format!("  replace  {}", update.file);
        if update.file != update.new_file {
            line = format!("{line} -> {}", update.new_file);
        }
        out.push(line + &yours(&update.file));
    }
    out.extend(plan.added.iter().map(|path| format!("  add      {path}")));
    let removed = plan.removed.iter();
    out.extend(removed.map(|path| format!("  remove   {path}{}", yours(path))));
    // Further copies of one file, which the new one takes the place of too
    out.extend(replaced.iter().map(|file| {
        let reason = file.reason.as_str();
        format!("  remove   {} (yours: {reason})", file.path)
    }));
    for kept in &plan.kept {
        out.push(format!(
            "  kept     {}: {}",
            kept.path,
            kept.reason.as_str()
        ));
    }
    if plan.download > 0 {
        let mib = plan.download as f64 / 1_048_576.0;
        out.push(format!("to download: {mib:.1} MiB"));
    }
    out
}

/// An interrupted change has to be undone before anything is planned.
fn recover(instances: &Instances, name: &str) {
    instances
        .snapshots(name)
        .and_then(|s| s.recover(report))
        .unwrap_or_else(|e| crate::cli::fail(e));
}

async fn apply(instances: &Instances, plan: &PackPlan, lines: Vec<String>, check: bool, yes: bool) {
    println!("{}", lines.join("\n"));
    if check {
        return;
    }
    confirm("Apply these changes?", yes);
    let show_progress = std::io::stderr().is_terminal();
    let result = instances
        .apply_pack(plan, |event| match event {
            PackEvent::Downloading { done, total } if show_progress => {
                eprint!("\rpack files: {done}/{total}");
                if done == total {
                    eprintln!();
                }
            }
            PackEvent::BackingUpWorld(world) => {
                eprintln!("{}: backing up world '{world}'", Status::Task.for_stderr());
            }
            PackEvent::Snapshot(event) => report(event),
            _ => {}
        })
        .await;
    match result {
        Ok(done) => println!(
            "{}: replaced {}, added {}, removed {}{}",
            Status::Ok.as_colored_str(),
            done.updated,
            done.added,
            done.removed,
            done.snapshot
                .map(|id| format!("; `rml instance rollback {} {id}` undoes it", plan.instance))
                .unwrap_or_default()
        ),
        Err(e) => crate::cli::fail(e),
    }
}

pub async fn upgrade(args: UpgradeArgs) {
    let instances = super::instances();
    if !args.check {
        recover(&instances, &args.name);
    }
    let mut options = PackUpdateOptions::default();
    options.take = args.take.clone();
    options.backup_worlds = !args.no_world_backup;
    let plan = instances
        .plan_pack_update(&args.name, &musutils::fs::expand(&args.archive), &options)
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));
    if plan.is_empty() {
        for line in lines(&plan) {
            println!("{line}");
        }
        println!("'{}' has this version already", args.name);
        return;
    }
    let lines = lines(&plan);
    apply(&instances, &plan, lines, args.check, args.yes).await;
}

pub async fn repair(args: RepairArgs) {
    let instances = super::instances();
    if !args.check {
        recover(&instances, &args.name);
    }
    let mut options = PackRepairOptions::default();
    options.archive = args.pack.map(musutils::fs::expand);
    options.files = args.files;
    let plan = instances
        .plan_pack_repair(&args.name, &options)
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));
    if plan.is_empty() {
        for line in lines(&plan) {
            println!("{line}");
        }
        let lost = |kept: &KeptFile| kept.reason == KeptReason::NeedsArchive;
        if !args.check && plan.kept.iter().any(lost) {
            crate::cli::fail("nothing was brought back: pass the .mrpack file with --pack");
        }
        println!("nothing to bring back in '{}'", args.name);
        return;
    }
    let lines = lines(&plan);
    apply(&instances, &plan, lines, args.check, args.yes).await;
}
