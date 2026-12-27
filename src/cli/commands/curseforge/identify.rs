use std::path::PathBuf;

use clap::Args;
use rmlib::extra::curseforge::{CurseForge, fingerprint_file};
use serde_json::json;

use super::output;

#[derive(Args, Debug)]
pub struct IdentifyArgs {
    #[arg(
        required = true,
        value_name = "PATH",
        help = "Mods, packs or modpacks on this computer"
    )]
    pub files: Vec<PathBuf>,
}

pub async fn handle(client: &CurseForge, args: IdentifyArgs, json: bool) {
    let mut prints = Vec::new();
    for path in args.files.iter().map(musutils::fs::expand) {
        match fingerprint_file(&path) {
            Ok(print) => prints.push((path, print)),
            Err(e) => crate::cli::fail(format!("{}: {e}", path.display())),
        }
    }
    let wanted: Vec<u32> = prints.iter().map(|(_, print)| *print).collect();
    let found = client.files_by_fingerprints(&wanted).await;
    let found = found.unwrap_or_else(|e| output::fail(e));
    let ids: Vec<u32> = found.iter().map(|found| found.id).collect();
    let projects = client.projects(&ids).await;
    let projects = projects.unwrap_or_else(|e| output::fail(e));
    let mut all = Vec::new();
    let mut unknown = false;
    for (path, print) in prints {
        let known = found
            .iter()
            .find(|found| found.file.file_fingerprint == u64::from(print));
        let project = known.and_then(|known| projects.iter().find(|p| p.id == known.id));
        unknown |= known.is_none();
        if json {
            all.push(json!({
                "path": path, "fingerprint": print, "project": project,
                "file": known.map(|known| &known.file),
            }));
            continue;
        }
        let path = output::one_line(&path.display().to_string());
        let Some(known) = known else {
            println!("{path}: not on CurseForge");
            continue;
        };
        println!(
            "{path}: {} ({}), file {} {}",
            output::one_line(project.map_or("unknown project", |p| p.name.as_str())),
            known.id,
            known.file.id,
            output::one_line(&known.file.display_name)
        );
    }
    if json {
        println!("{}", serde_json::Value::from(all));
    }
    if unknown {
        std::process::exit(1);
    }
}
