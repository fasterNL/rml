use clap::Args;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct InstallArgs {
    #[arg(
        help = "Game version ID to install (e.g., 1.20.4)",
        conflicts_with = "version_json"
    )]
    pub version_id: Option<String>,

    #[arg(
        long = "version-json",
        value_name = "PATH",
        help = "Path to a locally downloaded version JSON file",
        conflicts_with = "version_id"
    )]
    pub version_json: Option<PathBuf>,
    #[arg(short = 'j', long, help = "Print installation status as JSON")]
    pub json: bool,

    #[arg(short, long, value_name = "PATH")]
    pub directory: Option<PathBuf>,

    #[arg(short, long, value_name = "LIBS_PATH")]
    pub libs: Option<PathBuf>,

    #[arg(short, long, value_name = "ASSETS_PATH")]
    pub assets: Option<PathBuf>,

    #[arg(
        short,
        long,
        help = "Reuse existing downloads after checking available SHA-1 hashes"
    )]
    pub soft: bool,

    #[arg(long = "client", alias = "iclient", help = "Install client")]
    pub iclient: bool,

    #[arg(long = "libraries", alias = "ilibs", help = "Install libraries")]
    pub ilibs: bool,

    #[arg(long = "assets-only", alias = "iassets", help = "Install assets")]
    pub iassets: bool,

    #[arg(
        long = "library-concurrency",
        alias = "alibs",
        default_value_t = 16,
        help = "Max parallel library downloads"
    )]
    pub alibs: usize,

    #[arg(
        long = "asset-concurrency",
        alias = "aassets",
        default_value_t = 32,
        help = "Max parallel asset downloads"
    )]
    pub aassets: usize,
}

pub async fn handle(args: InstallArgs) {
    if args.version_id.is_none() && args.version_json.is_none() {
        crate::cli::fail(
            "you must provide either a version ID or a local JSON path via --version-json",
        );
    }

    let (iclient, ilibs, iassets) = if !args.iclient && !args.ilibs && !args.iassets {
        (true, true, true)
    } else {
        (args.iclient, args.ilibs, args.iassets)
    };

    let opts = rmlib::core::version::install::InstallOptions {
        version_id: args.version_id,
        json_path: args.version_json,
        versions: args.directory,
        libraries: args.libs,
        assets: args.assets,
        soft: args.soft,
        download_client: iclient,
        download_libraries: ilibs,
        download_assets: iassets,
        library_concurrency: args.alibs,
        asset_concurrency: args.aassets,
    };
    install_with_progress(opts, args.json)
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));
    if args.json {
        println!("{}", serde_json::json!({"ok":true}))
    } else {
        println!("Installation complete.")
    }
}

async fn install_with_progress(
    opts: rmlib::core::version::install::InstallOptions,
    json: bool,
) -> Result<(), rmlib::core::version::VersionError> {
    use std::io::IsTerminal;
    if json || !std::io::stderr().is_terminal() {
        return opts.install().await;
    }
    let task = opts.install();
    tokio::pin!(task);
    let mut ticks = tokio::time::interval(std::time::Duration::from_millis(150));
    let mut frames = ["|", "/", "-", "\\"].into_iter().cycle();
    loop {
        tokio::select! {
        result=&mut task=>{eprint!("\r\x1b[2K");return result}
        _=ticks.tick()=>eprint!("\r{} Installing Minecraft...",frames.next().unwrap_or("|")),
        }
    }
}
