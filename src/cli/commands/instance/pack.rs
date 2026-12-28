//! `rml instance upgrade` and `repair`: the modpack an instance was made from.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::instances::{
    Instances, KeptFile, KeptReason, PackEvent, PackPlan, PackRepairOptions, PackUpdateOptions,
};

#[cfg(feature = "curseforge")]
use super::curseforge;
use super::online::{self, Downloaded};
use super::snapshot::{ask, report};
#[cfg(feature = "curseforge")]
use crate::cli::commands::curseforge::{DownloadsFlag, key, output};
use crate::cli::commands::modrinth::ReleaseType;
#[cfg(feature = "resman-worlds")]
use crate::cli::commands::resman::worlds::Percent;
use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct UpgradeArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(
        value_name = "ARCHIVE",
        help = "Path to the .mrpack or .zip file of the other version (default: from the site of the modpack)",
        add = ArgValueCompleter::new(crate::cli::completion::pack_files)
    )]
    pub archive: Option<PathBuf>,

    #[arg(
        long,
        value_name = "V",
        conflicts_with = "archive",
        help = "Number or id of the version on the site (default: the newest for the same Minecraft)"
    )]
    pub version: Option<String>,

    #[arg(
        long,
        value_enum,
        default_value = "release",
        conflicts_with_all = ["archive", "version"],
        help = "Least stable releases to take from the site"
    )]
    pub channel: ReleaseType,

    #[arg(
        long,
        value_name = "PATH",
        help = "Take this file from the pack although it was changed or deleted; can be repeated"
    )]
    pub take: Vec<String>,

    #[arg(long, help = "Do not back up the worlds first")]
    pub no_world_backup: bool,

    #[cfg(feature = "curseforge")]
    #[command(flatten)]
    pub downloads: DownloadsFlag,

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
        help = "The .mrpack or .zip file of the instance, for files that were inside it",
        add = ArgValueCompleter::new(crate::cli::completion::pack_files)
    )]
    pub pack: Option<PathBuf>,

    #[cfg(feature = "curseforge")]
    #[command(flatten)]
    pub downloads: DownloadsFlag,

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
            sanitize(&plan.from.name),
            sanitize(&plan.from.version),
            sanitize(&plan.to.name),
            sanitize(&plan.to.version)
        ));
    }
    if let Some(step) = &plan.minecraft {
        out.push(format!(
            "Minecraft {} -> {}",
            sanitize(&step.from),
            sanitize(&step.to)
        ));
    }
    if let Some(step) = &plan.loader {
        out.push(format!(
            "Mod loader {} -> {}",
            sanitize(&step.from),
            sanitize(&step.to)
        ));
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
        out.push(sanitize(&line) + &yours(&update.file));
    }
    out.extend(
        plan.added
            .iter()
            .map(|path| format!("  add      {}", sanitize(path))),
    );
    let removed = plan.removed.iter();
    out.extend(removed.map(|path| format!("  remove   {}{}", sanitize(path), yours(path))));
    // Further copies of one file, which the new one takes the place of too
    out.extend(replaced.iter().map(|file| {
        let reason = file.reason.as_str();
        format!("  remove   {} (yours: {reason})", sanitize(&file.path))
    }));
    for kept in &plan.kept {
        out.push(format!(
            "  kept     {}: {}",
            sanitize(&kept.path),
            kept.reason.as_str()
        ));
    }
    for left_out in &plan.left_out {
        out.push(format!("  left out {}", sanitize(&left_out.to_string())));
    }
    #[cfg(feature = "curseforge")]
    out.extend(plan.blocked.iter().map(output::blocked));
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

/// Ends the line, for the next text.
#[cfg(feature = "resman-worlds")]
fn end(percent: &std::sync::Mutex<Percent>) {
    if let Ok(mut percent) = percent.lock() {
        *percent = Percent::default();
    }
}

async fn apply(
    instances: &Instances,
    plan: &PackPlan,
    lines: Vec<String>,
    check: bool,
    yes: bool,
) -> Result<(), String> {
    println!("{}", lines.join("\n"));
    if check {
        return Ok(());
    }
    ask("Apply these changes?", yes)?;
    let show_progress = std::io::stderr().is_terminal();
    #[cfg(feature = "resman-worlds")]
    let percent = std::sync::Mutex::new(Percent::default());
    let result = instances
        .apply_pack(plan, |event| match event {
            PackEvent::Downloading { done, total } if show_progress => {
                eprint!("\rpack files: {done}/{total}");
                if done == total {
                    eprintln!();
                }
            }
            #[cfg(feature = "resman-worlds")]
            PackEvent::WorldBackup(progress) => {
                if let Ok(percent) = percent.lock() {
                    percent.show(progress);
                }
            }
            PackEvent::BackingUpWorld(world) => {
                #[cfg(feature = "resman-worlds")]
                end(&percent);
                let world = sanitize(&world);
                eprintln!("{}: backing up world '{world}'", Status::Task.for_stderr());
            }
            PackEvent::Snapshot(event) => report(event),
            _ => {}
        })
        .await;
    #[cfg(feature = "resman-worlds")]
    end(&percent);
    let done = result.map_err(|e| e.to_string())?;
    println!(
        "{}: replaced {}, added {}, removed {}{}",
        Status::Ok.as_colored_str(),
        done.updated,
        done.added,
        done.removed,
        done.snapshot
            .map(|id| format!("; `rml instance rollback {} {id}` undoes it", plan.instance))
            .unwrap_or_default()
    );
    Ok(())
}

/// From the site of the modpack; `None` if there is no newer version.
async fn download(instances: &Instances, args: &UpgradeArgs) -> Option<Downloaded> {
    let (name, wanted) = (&args.name, args.version.as_deref());
    #[cfg(feature = "curseforge")]
    if instances.is_from_curseforge(name) {
        let downloads = args.downloads.dir();
        let downloads = downloads.as_deref();
        return curseforge::update(instances, name, wanted, args.channel, downloads).await;
    }
    let version = online::update(instances, name, wanted, args.channel.into()).await?;
    Some(online::download(&version).await)
}

pub async fn upgrade(args: UpgradeArgs) {
    let instances = super::instances();
    if !args.check {
        recover(&instances, &args.name);
    }
    let mut downloaded = None;
    let archive = match &args.archive {
        Some(archive) => musutils::fs::expand(archive),
        None => {
            let Some(found) = download(&instances, &args).await else {
                return;
            };
            downloaded.insert(found).archive.clone()
        }
    };
    let done = upgrade_to(&instances, args, &archive).await;
    drop(downloaded);
    done.unwrap_or_else(|e| crate::cli::fail(e));
}

async fn upgrade_to(
    instances: &Instances,
    args: UpgradeArgs,
    archive: &Path,
) -> Result<(), String> {
    let mut options = PackUpdateOptions::default();
    options.take = args.take;
    options.backup_worlds = !args.no_world_backup;
    #[cfg(feature = "curseforge")]
    if rmlib::extra::instances::is_curseforge_pack(archive) {
        options.curseforge = Some(key::client()?);
        options.downloads = args.downloads.dir();
    }
    let plan = instances
        .plan_pack_update(&args.name, archive, &options)
        .await
        .map_err(|e| e.to_string())?;
    if plan.is_empty() {
        for line in lines(&plan) {
            println!("{line}");
        }
        println!("'{}' has this version already", args.name);
        return Ok(());
    }
    let lines = lines(&plan);
    apply(instances, &plan, lines, args.check, args.yes).await?;
    #[cfg(feature = "curseforge")]
    if !args.check
        && let Some(waits) = still_waits(instances, &args.name, &plan, true)
    {
        eprintln!("{}: {waits}", Status::Warn.for_stderr());
    }
    Ok(())
}

pub async fn repair(args: RepairArgs) {
    let instances = super::instances();
    if !args.check {
        recover(&instances, &args.name);
    }
    let mut options = PackRepairOptions::default();
    options.archive = args.pack.map(musutils::fs::expand);
    options.files = args.files;
    #[cfg(feature = "curseforge")]
    if instances.is_from_curseforge(&args.name) {
        options.curseforge = key::optional();
        options.downloads = args.downloads.dir();
    }
    let plan = instances
        .plan_pack_repair(&args.name, &options)
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));
    #[cfg(feature = "curseforge")]
    let waits = still_waits(&instances, &args.name, &plan, options.curseforge.is_some());
    #[cfg(not(feature = "curseforge"))]
    let waits: Option<String> = None;
    if plan.is_empty() {
        for line in lines(&plan) {
            println!("{line}");
        }
        let lost = |kept: &KeptFile| kept.reason == KeptReason::NeedsArchive;
        if !args.check && plan.kept.iter().any(lost) {
            crate::cli::fail("nothing was brought back: pass the .mrpack or .zip file with --pack");
        }
        if let Some(waits) = waits {
            if !args.check {
                crate::cli::fail(waits);
            }
            eprintln!("{}: {waits}", Status::Warn.for_stderr());
            return;
        }
        println!("nothing to bring back in '{}'", args.name);
        return;
    }
    let lines = lines(&plan);
    apply(&instances, &plan, lines, args.check, args.yes)
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));
    if !args.check && !plan.left_out.is_empty() {
        println!(
            "'{}' does not wait for the files left out any more",
            args.name
        );
    }
    if let Some(waits) = waits.filter(|_| !args.check) {
        crate::cli::fail(waits);
    }
}

#[cfg(feature = "curseforge")]
fn still_waits(instances: &Instances, name: &str, plan: &PackPlan, asked: bool) -> Option<String> {
    if !plan.blocked.is_empty() {
        let finish = super::finish(name);
        return Some(format!(
            "'{name}' lacks files that only a browser may download: get them from the pages above, then {finish}"
        ));
    }
    let needs_key = |kept: &KeptFile| kept.reason == KeptReason::NeedsKey;
    let lacks = plan.kept.iter().any(needs_key) || !instances.awaited_files(name).is_empty();
    (lacks && !asked).then(|| format!("'{name}' lacks files; {}", key::MISSING))
}
