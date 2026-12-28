use clap::Args;
use rmlib::core::version::install::{
    DownloadBytes, InstallEvent, InstallOptions, InstallStage, install_with,
};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use crate::cli::text::sanitize_lines;

/// Set by `rml tui` for the commands it runs: progress comes as whole lines.
pub const TUI_PROGRESS: &str = "RML_TUI_PROGRESS";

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
            "{}: you must provide either a version ID or a local JSON path via --version-json",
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
    let report = match json_output {
        true => Report::Silent,
        false if std::io::stderr().is_terminal() => Report::Line,
        // `rml tui` shows whole lines only
        false if std::env::var_os(TUI_PROGRESS).is_some() => Report::Lines,
        false => Report::Silent,
    };
    let screen = Mutex::new(Screen::default());
    let bytes = DownloadBytes::default();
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
    #[cfg(feature = "discord")]
    let discord = crate::shared::discord::Game::of_installation(opts.version_id.as_deref());
    let install = bytes.track(install_with(&opts, |event| {
        #[cfg(feature = "discord")]
        if let Some(discord) = &discord {
            discord.event(&rmlib::extra::instances::PlayEvent::Install(event));
        }
        if report == Report::Silent {
            return;
        }
        let mut screen = screen.lock().expect("progress lock poisoned");
        match event {
            InstallEvent::Stage { stage } => {
                if screen.stage == Some(stage) {
                    return;
                }
                screen.stage = Some(stage);
                screen.counts = None;
                screen.end_line();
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
                                format!("native files → {}/natives/{}", libs.display(), id)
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
                screen.counts = Some((done, total, errors));
                if report == Report::Line {
                    screen.draw(stage, &bytes);
                }
            }
        }
    }));
    let mut install = std::pin::pin!(install);
    // A single large file makes no event of its own for a long time
    let mut tick = tokio::time::interval(Duration::from_millis(match report {
        Report::Lines => 1000,
        _ => 200,
    }));
    let done = loop {
        tokio::select! {
            done = &mut install => break done,
            _ = tick.tick(), if report != Report::Silent => {
                let mut screen = screen.lock().expect("progress lock poisoned");
                let downloaded = bytes.downloaded();
                if downloaded == screen.downloaded {
                    continue;
                }
                match (report, screen.stage) {
                    (Report::Line, Some(stage)) => screen.draw(stage, &bytes),
                    (Report::Lines, _) => {
                        screen.downloaded = downloaded;
                        eprintln!("Downloading: {}", amount(downloaded, bytes.total()));
                    }
                    _ => {}
                }
            }
        }
    };
    screen.lock().expect("progress lock poisoned").end_line();
    #[cfg(feature = "discord")]
    if let Some(discord) = &discord {
        discord.close();
    }
    if let Err(e) = done {
        eprintln!(
            "{}: {}",
            musutils::types::Status::Err.as_colored_str(),
            sanitize_lines(&e.to_string())
        );
        std::process::exit(1);
    }
    if report != Report::Silent && bytes.downloaded() > 0 {
        eprintln!(
            "{}: downloaded {}",
            musutils::types::Status::Ok.as_colored_str(),
            amount(bytes.downloaded(), bytes.total())
        );
    }
    if json_output {
        println!("{{\"ok\":true}}");
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Report {
    Silent,
    /// Written over itself, on a terminal.
    Line,
    Lines,
}

/// What the progress on a terminal shows.
#[derive(Default)]
struct Screen {
    stage: Option<InstallStage>,
    /// Done, all and failed downloads of the stage.
    counts: Option<(usize, usize, usize)>,
    downloaded: u64,
    /// Length of a line that is still written over, else 0.
    open: usize,
}

impl Screen {
    fn draw(&mut self, stage: InstallStage, bytes: &DownloadBytes) {
        self.downloaded = bytes.downloaded();
        let mut text = stage_name(stage).to_string();
        let mut finished = false;
        if let Some((done, total, errors)) = self.counts {
            text.push_str(&format!(": {done}/{total} downloads"));
            if errors > 0 {
                text.push_str(&format!(" ({errors} failed)"));
            }
            finished = done >= total;
        }
        text.push_str(&format!(", {}", amount(self.downloaded, bytes.total())));
        let status = if finished && self.counts.is_some_and(|c| c.2 == 0) {
            musutils::types::Status::Ok
        } else {
            musutils::types::Status::Inf
        };
        // Spaces cover what a longer line left
        eprint!(
            "\r{}: {text:<width$}",
            status.as_colored_str(),
            width = self.open
        );
        self.open = text.chars().count();
        if finished {
            self.end_line();
        }
    }

    fn end_line(&mut self) {
        if std::mem::take(&mut self.open) > 0 {
            eprintln!();
        }
    }
}

fn amount(downloaded: u64, total: u64) -> String {
    let mib = |bytes: u64| bytes as f64 / 1_048_576.0;
    format!("{:.1} of {:.1} MiB", mib(downloaded), mib(total))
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
