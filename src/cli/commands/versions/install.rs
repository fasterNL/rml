use clap::Args;
use rmlib::core::version::install::{InstallEvent, InstallOptions, InstallStage, install_with};
use std::io::IsTerminal;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct InstallArgs {
    #[arg(
        help = "Game version ID to install (e.g., 1.20.4)",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions),
        conflicts_with = "version_json"
    )]
    pub version_id: Option<String>,

    #[arg(
        short = 'j',
        long,
        alias = "version-json",
        value_name = "PATH",
        help = "Path to a locally downloaded version JSON file",
        conflicts_with = "version_id"
    )]
    pub version_json: Option<PathBuf>,

    #[arg(long, help = "Print machine-readable JSON output")]
    pub json: bool,

    #[arg(
        short,
        long,
        value_name = "PATH",
        help = "Path to the Minecraft versions directory"
    )]
    pub directory: Option<PathBuf>,

    #[arg(
        short,
        long,
        value_name = "LIBS_PATH",
        help = "Path to the libraries directory"
    )]
    pub libs: Option<PathBuf>,

    #[arg(
        short,
        long,
        value_name = "ASSETS_PATH",
        help = "Path to the Minecraft assets directory"
    )]
    pub assets: Option<PathBuf>,

    #[arg(short, long, help = "Perform a soft installation")]
    pub soft: bool,

    #[arg(long, help = "Install client")]
    pub iclient: bool,

    #[arg(long, alias = "libraries", help = "Install libraries")]
    pub ilibs: bool,

    #[arg(long, help = "Install assets")]
    pub iassets: bool,

    #[arg(long, help = "Install Java")]
    pub ijava: bool,

    #[arg(long, default_value_t = 150, help = "Max parallel library downloads")]
    pub alibs: usize,

    #[arg(long, default_value_t = 350, help = "Max parallel asset downloads")]
    pub aassets: usize,
}

pub async fn handle(args: InstallArgs) {
    if args.version_id.is_none() && args.version_json.is_none() {
        eprintln!(
            "{}: you must provide either a version ID or a local JSON path via --json",
            musutils::types::Status::Err.as_colored_str()
        );
        std::process::exit(1);
    }

    let (iclient, ilibs, iassets, ijava) =
        if !args.iclient && !args.ilibs && !args.iassets && !args.ijava {
            (true, true, true, true)
        } else {
            (args.iclient, args.ilibs, args.iassets, args.ijava)
        };

    let opts = InstallOptions {
        version_id: args.version_id,
        json_path: args.version_json,
        versions_path: args.directory,
        libs_path: args.libs,
        assets_path: args.assets,
        soft: args.soft,
        iclient,
        ilibs,
        iassets,
        ijava,
        runtime_path: None,
        alibs: args.alibs,
        aassets: args.aassets,
    };
    let json_output = args.json;
    let show_progress = !json_output && std::io::stderr().is_terminal();
    let last_stage = std::sync::Mutex::new(None);
    let paths = rmlib::core::version::install::resolve_installation_paths(
        opts.versions_path.clone(),
        opts.libs_path.clone(),
        opts.assets_path.clone(),
    );
    let runtime_path = opts.runtime_path.clone().or_else(|| {
        rmlib::core::config::Paths::load()
            .ok()
            .map(|p| p.runtime_pathbuf())
    });
    if let Err(e) = install_with(&opts, |event| {
        if !show_progress {
            return;
        }
        match event {
            InstallEvent::Stage { stage } => {
                let mut previous = last_stage.lock().expect("stage lock poisoned");
                if *previous == Some(stage) {
                    return;
                }
                *previous = Some(stage);
                drop(previous);
                let destination = paths
                    .as_ref()
                    .ok()
                    .map(|(_, _, _, versions, libs, assets)| {
                        let id = opts.version_id.as_deref().unwrap_or("<resolved version>");
                        match stage {
                            InstallStage::Resolve => {
                                format!("version metadata → {}/{}", versions.display(), id)
                            }
                            InstallStage::Client => {
                                format!("client JAR → {}/{}/{}.jar", versions.display(), id, id)
                            }
                            InstallStage::Libraries => format!("libraries → {}", libs.display()),
                            InstallStage::Natives => {
                                format!("native files → {}/{}/natives", libs.display(), id)
                            }
                            InstallStage::Assets => format!("assets → {}", assets.display()),
                            InstallStage::Java => runtime_path
                                .as_ref()
                                .map(|p| format!("runtime → {}", p.display()))
                                .unwrap_or_else(|| "runtime path from paths.json".into()),
                        }
                    })
                    .unwrap_or_default();
                eprintln!(
                    "{}: {}{}",
                    musutils::types::Status::Task.as_colored_str(),
                    stage_name(stage),
                    if destination.is_empty() {
                        String::new()
                    } else {
                        format!("; {destination}")
                    }
                );
            }
            InstallEvent::Progress {
                stage,
                done,
                total,
                errors,
            } => {
                eprint!(
                    "\r{}: {}: {done}/{total} downloads",
                    musutils::types::Status::Inf.as_colored_str(),
                    stage_name(stage)
                );
                if errors > 0 {
                    eprint!(" ({errors} failed)");
                }
                if done >= total {
                    if errors == 0 {
                        eprintln!(
                            "\r{}: {}: {done}/{total} downloads",
                            musutils::types::Status::Ok.as_colored_str(),
                            stage_name(stage)
                        );
                    } else {
                        eprintln!();
                    }
                }
            }
        }
    })
    .await
    {
        eprintln!("{}: {}", musutils::types::Status::Err.as_colored_str(), e);
        std::process::exit(1);
    }
    if json_output {
        println!("{{\"ok\":true}}");
    }
}

fn stage_name(stage: InstallStage) -> &'static str {
    match stage {
        InstallStage::Resolve => "Resolving version",
        InstallStage::Client => "Client",
        InstallStage::Libraries => "Libraries",
        InstallStage::Natives => "Native libraries",
        InstallStage::Assets => "Assets",
        InstallStage::Java => "Java runtime",
    }
}
