use clap::Args;
use musutils::types::Status;

use rmlib::extra::modrinth::dto::{InstallResult, InstallSource, SkippedDependency};
use rmlib::extra::modrinth::install;

use super::InstallFlags;
use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct InstallArgs {
    #[arg(
        value_name = "ID_OR_SLUG",
        num_args = 1..,
        required=true,
        help = "One or more project slugs/IDs (separate with spaces)"
    )]
    pub targets: Vec<String>,

    #[command(flatten)]
    pub flags: InstallFlags,
}

pub async fn handler(args: InstallArgs, json: bool) {
    let game_path = args.flags.game_path.clone().map(musutils::fs::expand);
    let params = match args.flags.to_params(game_path) {
        Ok(p) => p,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    let mut merged = InstallResult {
        source: InstallSource::Project,
        project_type: None,
        installed: Vec::new(),
        skipped: Vec::<SkippedDependency>::new(),
    };

    let targets: Vec<String> = args
        .targets
        .iter()
        .flat_map(|t| t.split_whitespace().map(str::to_string))
        .collect();

    if targets.is_empty() {
        crate::cli::fail("expected at least one project")
    }
    #[cfg(all(feature = "instances", feature = "resman-mods"))]
    if let Some(instance) = &args.flags.instance {
        let wanted = super::Wanted::Projects(&targets);
        return super::into_instance(&args.flags, instance, wanted, json).await;
    }
    #[cfg(feature = "server")]
    if let Some(server) = &args.flags.server {
        let wanted = super::Wanted::Projects(&targets);
        return super::into_server(&args.flags, server, wanted, json).await;
    }
    let mut failed = false;
    for target in &targets {
        match install::install_project(target, &params).await {
            Ok(result) => {
                if merged.project_type.is_none() {
                    merged.project_type = result.project_type;
                }
                merged.installed.extend(result.installed);
                merged.skipped.extend(result.skipped);
            }
            Err(e) => {
                failed = true;
                eprintln!(
                    "{}: install of {:?} failed: {}",
                    Status::Err.for_stderr(),
                    target,
                    sanitize(&e.to_string())
                );
            }
        }
    }

    if merged.installed.is_empty() && merged.skipped.is_empty() && failed {
        std::process::exit(1);
    }

    super::output::print_result(&merged, json);
    if failed {
        std::process::exit(1)
    }
}
