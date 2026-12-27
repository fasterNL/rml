use clap::Args;
use std::path::PathBuf;

use crate::cli::text::{sanitize, sanitize_lines};

#[derive(Args, Debug, Clone)]
pub struct VerifyArgs {
    #[arg(help = "Installed Minecraft version ID", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions))]
    pub version_id: String,
    #[arg(long, help = "Redownload missing or corrupt files")]
    pub repair: bool,
    #[arg(long, value_name = "DIR")]
    pub versions: Option<PathBuf>,
    #[arg(long, value_name = "DIR")]
    pub libs: Option<PathBuf>,
    #[arg(long, value_name = "DIR")]
    pub assets: Option<PathBuf>,
    #[arg(short = 'j', long, help = "Print the report as JSON")]
    pub json: bool,
}

pub async fn handler(args: VerifyArgs) {
    let configured = match rmlib::core::config::Paths::load() {
        Ok(paths) => paths,
        Err(error) => verify_fail(format!("cannot load paths config: {error}")),
    };
    let versions = args
        .versions
        .unwrap_or_else(|| musutils::fs::expand(&configured.versions));
    let libs = args
        .libs
        .unwrap_or_else(|| musutils::fs::expand(&configured.libs));
    let assets = args
        .assets
        .unwrap_or_else(|| musutils::fs::expand(&configured.assets));
    if args.repair {
        eprintln!(
            "{}: checking Minecraft {} before repair",
            musutils::types::Status::Task.as_colored_str(),
            args.version_id
        );
        eprintln!(
            "{}: versions: {}",
            musutils::types::Status::Inf.as_colored_str(),
            versions.display()
        );
        eprintln!(
            "{}: libraries: {}",
            musutils::types::Status::Inf.as_colored_str(),
            libs.display()
        );
        eprintln!(
            "{}: assets: {}",
            musutils::types::Status::Inf.as_colored_str(),
            assets.display()
        );
    }
    let report = rmlib::core::version::install::verify_installation_with(
        &args.version_id,
        &versions,
        &libs,
        &assets,
        args.repair,
        |event| {
            use rmlib::core::version::install::{InstallEvent, InstallStage};
            if !args.repair {
                return;
            }
            match event {
                InstallEvent::Stage { stage } => eprintln!(
                    "{}: {}",
                    musutils::types::Status::Task.as_colored_str(),
                    verify_stage_name(stage)
                ),
                InstallEvent::Progress {
                    stage,
                    done,
                    total,
                    errors,
                } if matches!(stage, InstallStage::Libraries | InstallStage::Assets) => {
                    eprint!(
                        "\r{}: {}: {done}/{total} downloads",
                        musutils::types::Status::Inf.as_colored_str(),
                        verify_stage_name(stage)
                    );
                    if errors > 0 {
                        eprint!(" ({errors} failed)");
                    }
                    if done >= total {
                        eprintln!();
                    }
                }
                InstallEvent::Progress { .. } => {}
            }
        },
    )
    .await
    .unwrap_or_else(|error| verify_fail(error));
    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else if report.missing.is_empty() && report.corrupt.is_empty() {
        if report.repaired {
            println!(
                "{}: Minecraft {} repair completed; all checked files are healthy",
                musutils::types::Status::Ok.as_colored_str(),
                report.version_id
            );
        } else {
            println!(
                "{}: Minecraft {} installation is healthy",
                musutils::types::Status::Ok.as_colored_str(),
                report.version_id
            );
        }
    } else {
        let files = |paths: &[String]| {
            let paths: Vec<String> = paths.iter().map(|path| sanitize(path)).collect();
            paths.join("\n")
        };
        eprintln!(
            "{}: Minecraft {} still has problems after {}:\nMissing files:\n{}\nCorrupt files:\n{}",
            musutils::types::Status::Err.as_colored_str(),
            report.version_id,
            if report.repaired {
                "repair"
            } else {
                "verification"
            },
            files(&report.missing),
            files(&report.corrupt)
        );
    }
    if !report.missing.is_empty() || !report.corrupt.is_empty() {
        std::process::exit(1);
    }
}

fn verify_fail(error: impl std::fmt::Display) -> ! {
    eprintln!(
        "{}: {}",
        musutils::types::Status::Err.as_colored_str(),
        sanitize_lines(&error.to_string())
    );
    std::process::exit(1)
}

fn verify_stage_name(stage: rmlib::core::version::install::InstallStage) -> &'static str {
    use rmlib::core::version::install::InstallStage;
    match stage {
        InstallStage::Resolve => "Resolving version metadata",
        InstallStage::Client => "Repairing client JAR",
        InstallStage::Libraries => "Repairing libraries",
        InstallStage::Natives => "Rebuilding native libraries",
        InstallStage::Assets => "Repairing assets",
        InstallStage::Java => "Java runtime",
    }
}
