//! An upgrade or installation as it is shown, and applied to a server.

#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders"
))]
use std::io::IsTerminal;

use musutils::types::Status;
#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders"
))]
use rmlib::extra::instances::{Instances, UpgradeError, UpgradeEvent};
use rmlib::extra::instances::{ModSource, UpgradePlan};
use serde_json::json;

#[cfg(feature = "curseforge")]
use crate::cli::commands::curseforge::output::blocked;
use crate::cli::commands::instance::snapshot::confirm;
#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders"
))]
use crate::cli::commands::instance::snapshot::report;
use crate::cli::text::sanitize;

const BLOCKED: &str = "blocked by the problems above; --allow-incompatible overrides";

pub fn lines(plan: &UpgradePlan) -> Vec<String> {
    let mut out = vec![plan.target()];
    // Without CurseForge there is only one site
    let from = |source: ModSource| match plan.asked_curseforge {
        true => format!(" from {source}"),
        false => String::new(),
    };
    for m in &plan.upgrades {
        out.push(format!(
            "  upgrade  {} ({}) -> {} ({}){}",
            m.file,
            m.from_version,
            m.new_file,
            m.to_version,
            from(m.source)
        ));
    }
    for m in &plan.added {
        let by = if m.needed_by.is_empty() {
            String::new()
        } else {
            format!(", required by {}", m.needed_by)
        };
        let from = from(m.source);
        out.push(format!("  add      {} ({}){from}{by}", m.file, m.version));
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
    #[cfg(feature = "curseforge")]
    out.extend(plan.blocked.iter().map(blocked));
    if let Some(error) = &plan.curseforge_error {
        out.push(format!("  no answer from CurseForge: {error}"));
    }
    out.push(format!("{} up to date", plan.up_to_date.len()));
    #[cfg(feature = "curseforge")]
    if !plan.blocked.is_empty() {
        out.push("get the files for a browser from the pages, then repeat with --downloads".into());
    }
    // The sites and the files of mods can say anything
    out.iter().map(|line| sanitize(line)).collect()
}

pub fn to_json(plan: &UpgradePlan, applied: bool, snapshot: Option<u64>) -> serde_json::Value {
    #[cfg_attr(not(feature = "curseforge"), allow(unused_mut))]
    let mut out = json!({
        "instance": plan.instance,
        "game_version": plan.game_version,
        "loader": plan.loader,
        "upgrades": plan.upgrades.iter().map(|m| json!({
            "file": m.file, "new_file": m.new_file, "enabled": m.enabled,
            "project_id": m.project_id, "from": m.from_version, "to": m.to_version,
            "source": m.source.as_str(),
        })).collect::<Vec<_>>(),
        "added": plan.added.iter().map(|m| json!({
            "file": m.file, "project_id": m.project_id, "version": m.version,
            "needed_by": m.needed_by, "source": m.source.as_str(),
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
        "curseforge_error": plan.curseforge_error,
        "applied": applied,
        "snapshot": snapshot,
    });
    #[cfg(feature = "curseforge")]
    {
        out["blocked"] = json!(plan.blocked);
    }
    out
}

/// What the command line says about going on.
pub struct Answers {
    pub check: bool,
    pub yes: bool,
    pub allow_incompatible: bool,
    pub json: bool,
}

#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders"
))]
/// Shows the plan of an instance, asks and applies it, keeping a snapshot.
pub async fn apply_to_instance(instances: &Instances, mut plan: UpgradePlan, answers: Answers) {
    if stop_or_ask(&plan, &answers) {
        return;
    }
    let show_progress = std::io::stderr().is_terminal();
    let result = instances
        .apply_upgrade(&plan, answers.allow_incompatible, |event| match event {
            UpgradeEvent::Downloading { file, done, total } if show_progress => {
                downloading(&file, done, total)
            }
            UpgradeEvent::Snapshot(event) => report(event),
            _ => {}
        })
        .await;
    match result {
        Ok(done) if answers.json => println!("{}", to_json(&plan, true, done.snapshot)),
        Ok(done) => println!(
            "{}: upgraded {}, added {}{}",
            Status::Ok.as_colored_str(),
            done.upgraded,
            done.added,
            done.snapshot
                .map(|id| format!("; `rml instance rollback {} {id}` undoes it", plan.instance))
                .unwrap_or_default()
        ),
        // Found in the downloaded files, so they were not in the plan
        Err(UpgradeError::Blocked(problems)) => {
            for problem in &problems {
                let problem = crate::cli::text::sanitize(&problem.to_string());
                eprintln!("  problem  {problem}");
            }
            if answers.json {
                plan.problems = problems;
                println!("{}", to_json(&plan, false, None));
            }
            crate::cli::fail(BLOCKED)
        }
        Err(e) => {
            let text: Vec<String> = e.to_string().lines().map(sanitize).collect();
            crate::cli::fail(text.join("\n"))
        }
    }
}

/// Prints the plan and asks about it; true if there is nothing to go on with.
fn stop_or_ask(plan: &UpgradePlan, answers: &Answers) -> bool {
    let stops = answers.check
        || plan.is_empty()
        || (!plan.problems.is_empty() && !answers.allow_incompatible);
    if !answers.json {
        println!("{}", lines(plan).join("\n"));
    } else if stops {
        println!("{}", to_json(plan, false, None));
    } else if !answers.yes {
        // Standard output is for the JSON result; the question needs the plan
        eprintln!("{}", lines(plan).join("\n"));
    }
    if answers.check || plan.is_empty() {
        return true;
    }
    if stops {
        crate::cli::fail(BLOCKED);
    }
    confirm("Apply these changes?", answers.yes);
    false
}

fn downloading(file: &str, done: usize, total: usize) {
    eprintln!(
        "{}: downloading {}/{total}: {}",
        Status::Task.for_stderr(),
        done + 1,
        sanitize(file)
    )
}

#[cfg(feature = "server")]
pub use server::{apply_to_server, need_loader, recover, server_fail, servers};

#[cfg(feature = "server")]
mod server {
    use std::io::IsTerminal;

    use musutils::types::Status;
    use rmlib::extra::instances::{UpgradeEvent, UpgradePlan};
    use rmlib::extra::server::{ServerContent, ServerCore, ServerError, Servers};

    use super::{Answers, downloading, stop_or_ask, to_json};

    pub fn servers() -> Servers {
        Servers::load().unwrap_or_else(|e| crate::cli::fail(e))
    }

    /// Finishes a change that was interrupted.
    pub fn recover(servers: &Servers, name: &str) {
        servers
            .recover_content(name)
            .unwrap_or_else(|e| server_fail(e));
    }

    /// Ends here if nothing can be looked up for a custom server, as its loader is
    /// not known.
    pub fn need_loader(servers: &Servers, name: &str) {
        let content = servers.get(name).and_then(|server| server.content());
        if let Ok(Some(ServerContent::Mods)) = content {
            let hint =
                crate::cli::commands::server::loads_hint(name, "fabric|quilt|neoforge|forge");
            crate::cli::fail(format!(
                "the loader of server '{name}' is not known\n{hint}"
            ));
        }
    }

    pub fn server_fail(error: ServerError) -> ! {
        match error {
            ServerError::AlreadyRunning(name) => crate::cli::fail(format!(
                "server '{name}' is running: stop it first with `rml server stop {name}`"
            )),
            e => {
                // It can hold what a file or the network said
                let text = e.to_string();
                let text: Vec<String> = text.lines().map(crate::cli::text::sanitize).collect();
                let mut text = text.join("\n");
                if let ServerError::NoContent(name) = &e {
                    let custom = servers()
                        .core(name)
                        .is_ok_and(|c| c.core == ServerCore::Custom);
                    let hint = if custom {
                        crate::cli::commands::server::loads_hint(name, "mods|plugins|...")
                    } else {
                        format!("run `rml server edit {name} --core <CORE>`")
                    };
                    text = format!("{text}\n{hint}");
                }
                crate::cli::fail(text)
            }
        }
    }

    /// Shows the plan, asks and applies it, like an upgrade of an instance.
    pub async fn apply_to_server(servers: &Servers, plan: UpgradePlan, answers: Answers) {
        if stop_or_ask(&plan, &answers) {
            return;
        }

        let show_progress = std::io::stderr().is_terminal();
        let result = servers
            .apply_content(&plan, answers.allow_incompatible, |event| {
                if let UpgradeEvent::Downloading { file, done, total } = event
                    && show_progress
                {
                    downloading(&file, done, total)
                }
            })
            .await;
        match result {
            Ok(_) if answers.json => println!("{}", to_json(&plan, true, None)),
            Ok(done) => println!(
                "{}: upgraded {}, added {}; a server started before needs `rml server restart {}`{}",
                Status::Ok.as_colored_str(),
                done.upgraded,
                done.added,
                plan.instance,
                done.replaced
                    .map(|dir| format!("; the replaced files are in {}", dir.display()))
                    .unwrap_or_default()
            ),
            Err(e) => server_fail(e),
        }
    }
}
