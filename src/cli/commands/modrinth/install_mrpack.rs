use clap::Args;
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct InstallMrpackArgs {
    #[arg(value_name = "ARCHIVE", help = "Path to a Modrinth .mrpack archive")]
    pub archive: PathBuf,
    #[arg(
        long,
        value_name = "DIR",
        help = "Minecraft game directory (default: ~/.minecraft)"
    )]
    pub game_path: Option<PathBuf>,
}

pub async fn handler(args: InstallMrpackArgs, json: bool) {
    let game = args
        .game_path
        .map(musutils::fs::expand)
        .unwrap_or_else(|| musutils::fs::expand("~/.minecraft"));
    match rmlib::extra::modrinth::install_mrpack(&args.archive, &game).await {
        Ok(paths) if json => println!("{}", serde_json::json!({"ok":true,"installed":paths})),
        Ok(paths) => {
            eprintln!(
                "{}: installed {} pack files into {}",
                musutils::types::Status::Ok.as_auto_colored_str(),
                paths.len(),
                game.display()
            );
        }
        Err(e) => crate::cli::fail(format_args!("mrpack installation failed: {e}")),
    }
}
