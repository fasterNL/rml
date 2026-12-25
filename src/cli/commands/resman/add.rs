//! `rml resman <mods|resourcepacks|shaders|plugins> add`.

use std::fmt::Display;
use std::path::{Path, PathBuf};

#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders"
))]
use clap::{Args, ValueHint};
use serde_json::json;

use crate::cli::text::sanitize;

/// The files, and the instance or directory that gets them.
#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders"
))]
#[derive(Args, Debug, Clone)]
pub struct AddArgs {
    #[arg(
        value_name = "FILE",
        required = true,
        value_hint = ValueHint::FilePath,
        help = "Files to copy in; an existing one is never replaced"
    )]
    pub files: Vec<PathBuf>,

    #[cfg(feature = "instances")]
    #[arg(
        long = "instance-name",
        value_name = "NAME",
        conflicts_with_all = ["game_path", "dir"],
        help = "Add to this instance",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance_name: Option<String>,

    #[arg(
        long = "game-path",
        value_name = "DIR",
        help = "Game directory to add to"
    )]
    pub game_path: Option<PathBuf>,

    #[arg(
        long,
        value_name = "DIR",
        help = "Directory to add to (overrides --game-path)"
    )]
    pub dir: Option<PathBuf>,

    #[arg(short = 'j', long, help = "Print results as JSON")]
    pub json: bool,
}

#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders"
))]
impl AddArgs {
    /// The `folder` of what was named, else of the game directory.
    pub fn directory(&self, folder: &str) -> Result<PathBuf, String> {
        if let Some(dir) = &self.dir {
            return Ok(musutils::fs::expand(dir));
        }
        #[cfg(feature = "instances")]
        if let Some(name) = &self.instance_name {
            let instances = crate::cli::commands::instance::instances();
            let instance = instances.get(name).map_err(|e| e.to_string())?;
            return Ok(instance.dir.join(folder));
        }
        Ok(super::game_directory(self.game_path.as_deref())?.join(folder))
    }
}

/// Copies every file and says which could not be; exits with 1 then.
pub fn copy<E: Display>(
    files: &[PathBuf],
    dir: &Path,
    json: bool,
    add: impl Fn(&Path, &Path) -> Result<PathBuf, E>,
) -> bool {
    let shown = |path: &Path| sanitize(&path.display().to_string());
    let (mut added, mut failed) = (Vec::new(), Vec::new());
    for file in files {
        let file = musutils::fs::expand(file);
        match add(&file, dir) {
            Ok(path) => {
                if !json {
                    println!("Added {}", shown(&path));
                }
                added.push(path);
            }
            Err(e) => {
                let e = sanitize(&e.to_string());
                if !json {
                    eprintln!(
                        "{}: {}: {e}",
                        musutils::types::Status::Err.for_stderr(),
                        shown(&file)
                    );
                }
                failed.push(json!({"file": file, "error": e}));
            }
        }
    }
    if json {
        println!("{}", json!({"added": added, "failed": failed}));
    }
    failed.is_empty()
}
