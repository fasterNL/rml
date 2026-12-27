use std::path::PathBuf;

use clap::Args;
use musutils::types::Status;

use rmlib::extra::resman::mods as rm;

use crate::cli::text::printable;

#[derive(Args, Debug, Clone)]
pub struct ToggleArgs {
    #[arg(help = "Mod id (matched against ModInfo::id)")]
    pub id: Option<String>,

    #[arg(long, help = "Local file to manage")]
    pub file: Option<PathBuf>,
    #[arg(long, help = "Minecraft game directory")]
    pub game_path: Option<PathBuf>,
    #[arg(long, help = "Directory to scan for mods")]
    pub dir: Option<PathBuf>,
    #[cfg(feature = "server")]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["game_path", "dir", "file"],
        help = "A server of yours",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub server: Option<String>,
    #[arg(short = 'j', long, help = "Print results as JSON")]
    pub json: bool,
}

pub enum Action {
    Enable,
    Disable,
    Toggle,
}

pub fn handler(args: ToggleArgs, action: Action) {
    #[cfg(feature = "server")]
    let done = args.server.as_deref().map(|server| {
        super::super::server_content(server, "mods").unwrap_or_else(|e| crate::cli::fail(e));
        super::super::server_change(server)
    });
    let target = match resolve_target(&args) {
        Ok(p) => p,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    let result = match action {
        Action::Enable => rm::enable(&target).map(|p| (p, true)),
        Action::Disable => rm::disable(&target).map(|p| (p, false)),
        Action::Toggle => rm::toggle(&target),
    };

    match result {
        Ok((path, enabled)) => {
            if args.json {
                println!(
                    "{}",
                    serde_json::json!({ "path": path.to_string_lossy(), "enabled": enabled })
                );
            } else {
                let state = if enabled { "enabled" } else { "disabled" };
                println!(
                    "{}: {} -> {} ({})",
                    Status::Ok.as_auto_colored_str(),
                    printable(target.display()),
                    printable(path.display()),
                    state
                );
            }
        }
        Err(e) => crate::cli::fail(e),
    }
    #[cfg(feature = "server")]
    if let Some(done) = done {
        done();
    }
}

fn resolve_target(args: &ToggleArgs) -> Result<PathBuf, String> {
    if let Some(f) = &args.file {
        if !f.is_file() {
            return Err("mod file not found".into());
        }
        return Ok(f.clone());
    }
    #[cfg(feature = "server")]
    if let (Some(server), Some(id)) = (&args.server, &args.id) {
        return super::find(&super::super::server_content(server, "mods")?, id);
    }
    let dir = match &args.dir {
        Some(d) => musutils::fs::expand(d),
        None => super::super::game_directory(args.game_path.as_deref())?.join("mods"),
    };
    let id = args
        .id
        .as_deref()
        .ok_or_else(|| "mod id is required when --file is not given".to_string())?;
    let found = rm::info_by_id(&dir, id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("mod not found: {id}"))?;
    Ok(found.path)
}
