use std::path::PathBuf;

use clap::Args;
use musutils::types::Status;
use rmlib::extra::curseforge::{CurseForge, InstallParams, InstallResult, Project};
use rmlib::extra::modrinth::compatible_loaders;

use super::{DownloadsFlag, output};
use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct InstallArgs {
    #[arg(
        value_name = "ID_OR_SLUG",
        num_args = 1..,
        required = true,
        help = "One or more project numbers or the names in their addresses (separate with spaces)"
    )]
    pub targets: Vec<String>,

    #[arg(
        long,
        value_name = "NUMBER",
        help = "This file of the project instead of the newest, see `rml curseforge files`"
    )]
    pub file: Option<u32>,

    #[arg(
        short = 't',
        long,
        value_enum,
        value_name = "TYPE",
        help = "Its type, if projects of several types have this name"
    )]
    pub r#type: Option<super::ProjectKind>,

    #[cfg(all(feature = "instances", feature = "resman-mods"))]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["game_path", "install_dir", "game_version", "loader", "overwrite"],
        help = "Install mods into an instance: show the plan, keep a snapshot",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance: Option<String>,

    #[cfg(all(feature = "instances", feature = "resman-mods"))]
    #[arg(
        short,
        long,
        requires = "instance",
        help = "With --instance: do not ask for confirmation"
    )]
    pub yes: bool,

    #[cfg(all(feature = "instances", feature = "resman-mods"))]
    #[arg(
        long,
        requires = "instance",
        help = "With --instance: proceed despite incompatibilities and unmet dependencies"
    )]
    pub allow_incompatible: bool,

    #[arg(long, value_name = "DIR", help = "Game directory for installation")]
    pub game_path: Option<PathBuf>,

    #[arg(long, value_name = "DIR", help = "Explicit installation directory")]
    pub install_dir: Option<PathBuf>,

    #[arg(
        long = "game-version",
        value_name = "VERSION",
        help = "Minecraft version filter",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub game_version: Option<String>,

    #[arg(
        long,
        value_name = "LOADER",
        help = "Mod loader filter",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::curseforge_loaders)
    )]
    pub loader: Vec<String>,

    #[arg(
        long = "version-type",
        value_enum,
        value_name = "TYPE",
        help = "Least stable releases to take: release | beta | alpha"
    )]
    pub version_type: Option<super::ReleaseType>,

    #[arg(long, help = "Also install required dependencies")]
    pub deps: bool,

    #[arg(long, help = "Overwrite existing files")]
    pub overwrite: bool,

    #[command(flatten)]
    pub downloads: DownloadsFlag,
}

async fn projects(client: &CurseForge, args: &InstallArgs) -> Vec<Project> {
    let class = args.r#type.map(Into::into);
    let mut found: Vec<Project> = Vec::new();
    let targets = args.targets.iter().flat_map(|t| t.split_whitespace());
    let numbers: Vec<u32> = targets.clone().filter_map(|t| t.parse().ok()).collect();
    let numbered = client.projects(&numbers).await;
    let numbered = numbered.unwrap_or_else(|e| output::fail(e));
    for target in targets {
        let known = numbered.iter().find(|p| target.parse() == Ok(p.id));
        let project = match known {
            Some(project) => Ok(project.clone()),
            None => client.find_project(target, class).await,
        };
        let project = project.unwrap_or_else(|e| output::fail(format!("{target:?}: {e}")));
        if !found.iter().any(|known| known.id == project.id) {
            found.push(project);
        }
    }
    if found.is_empty() {
        crate::cli::fail("expected at least one project");
    }
    if args.file.is_some() && found.len() > 1 {
        crate::cli::fail("--file is for one project");
    }
    found
}

pub async fn handle(client: &CurseForge, args: InstallArgs, json: bool) {
    let downloads = args.downloads.dir();
    let projects = projects(client, &args).await;
    #[cfg(all(feature = "instances", feature = "resman-mods"))]
    if let Some(instance) = &args.instance {
        return into_instance(client, &args, instance, &projects, downloads, json).await;
    }
    let mut params = InstallParams::default();
    params.game_path = args.game_path.map(musutils::fs::expand);
    params.install_dir = args.install_dir.map(musutils::fs::expand);
    params.minecraft_version = args.game_version;
    for loader in args.loader.iter().flat_map(|l| compatible_loaders(l)) {
        if !params.loaders.contains(&loader) {
            params.loaders.push(loader);
        }
    }
    params.channel = args.version_type.map(Into::into).unwrap_or_default();
    params.install_required_dependencies = args.deps;
    params.overwrite = args.overwrite;
    params.downloads = downloads;

    let mut merged = InstallResult::default();
    let mut failed = false;
    for project in &projects {
        match client.install(project, args.file, &params).await {
            Ok(result) => {
                merged.installed.extend(result.installed);
                merged.blocked.extend(result.blocked);
                merged.skipped.extend(result.skipped);
            }
            Err(e) => {
                failed = true;
                eprintln!(
                    "{}: install of {} failed: {}",
                    Status::Err.for_stderr(),
                    output::one_line(&project.name),
                    output::one_line(&e.to_string())
                );
            }
        }
    }
    let is_empty = merged.installed.is_empty() && merged.skipped.is_empty();
    if failed && is_empty && merged.blocked.is_empty() {
        std::process::exit(1);
    }
    if json {
        output::json(&merged);
    } else {
        print(&merged);
    }
    if failed || !merged.blocked.is_empty() {
        std::process::exit(1);
    }
}

fn print(result: &InstallResult) {
    println!(
        "{}: installed {} file(s)",
        Status::Ok.as_auto_colored_str(),
        result.installed.len()
    );
    for file in &result.installed {
        let path = sanitize(&file.path.display().to_string());
        println!("- {path} ({} bytes)", file.bytes);
    }
    for skipped in &result.skipped {
        eprintln!(
            "{}: skipped required dependency {} {} ({})",
            Status::Warn.for_stderr(),
            skipped.project_id,
            output::one_line(&skipped.title),
            skipped.reason.as_str()
        );
    }
    output::tell_blocked(&result.blocked, "repeat the command with --downloads");
}

#[cfg(all(feature = "instances", feature = "resman-mods"))]
async fn into_instance(
    client: &CurseForge,
    args: &InstallArgs,
    name: &str,
    projects: &[Project],
    downloads: Option<PathBuf>,
    json: bool,
) {
    use crate::cli::commands::instance::{instances, snapshot::report};
    use crate::cli::commands::plan;

    let instances = instances();
    instances
        .snapshots(name)
        .and_then(|snapshots| snapshots.recover(report))
        .unwrap_or_else(|e| crate::cli::fail(e));
    let wanted: Vec<_> = projects.iter().map(|p| (p.id, args.file)).collect();
    let channel = args.version_type.map(Into::into).unwrap_or_default();
    let planned = instances
        .plan_curseforge_install(client, name, &wanted, channel, downloads.as_deref())
        .await
        .unwrap_or_else(|e| output::fail(e));
    let answers = plan::Answers {
        check: false,
        yes: args.yes,
        allow_incompatible: args.allow_incompatible,
        json,
    };
    let left = planned.blocked.len();
    plan::apply_to_instance(&instances, planned, answers).await;
    if left > 0 {
        crate::cli::fail("not everything was installed: some files are for a browser");
    }
}
