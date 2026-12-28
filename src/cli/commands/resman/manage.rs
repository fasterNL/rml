use crate::cli::fail;
use crate::cli::text::printable;
use clap::Args;
use serde_json::json;
#[cfg(feature = "modrinth")]
use std::path::Path;
use std::path::PathBuf;

#[derive(Args, Debug, Clone)]
pub struct RemoveArgs {
    /// Local file to delete
    #[arg(long, help = "Local file to manage")]
    file: PathBuf,
    #[arg(short = 'j', long, help = "Print results as JSON")]
    json: bool,
}

impl RemoveArgs {
    #[cfg(feature = "resman-mods")]
    pub fn new(file: PathBuf, json: bool) -> Self {
        Self { file, json }
    }
}

fn local_file(file: PathBuf, extension: &str) -> PathBuf {
    let file = musutils::fs::expand(file);
    if !file.is_file()
        || file.is_symlink()
        || !file.file_name().and_then(|s| s.to_str()).is_some_and(|s| {
            s.strip_suffix(".disabled")
                .unwrap_or(s)
                .ends_with(extension)
        })
    {
        fail(format!(
            "expected a regular {extension} or {extension}.disabled file"
        ))
    }
    file
}

/// Before an update: keeps a copy as `<file>.removed`, or `<file>.removed.N` when earlier backups exist.
/// `hard_link` never overwrites, so no backup is ever lost.
#[cfg(feature = "modrinth")]
pub(crate) fn backup(path: &Path) -> std::io::Result<PathBuf> {
    let mut number = 0u32;
    loop {
        let mut name = path.as_os_str().to_owned();
        name.push(".removed");
        if number > 0 {
            name.push(format!(".{number}"));
        }
        let dst = PathBuf::from(name);
        match std::fs::hard_link(path, &dst) {
            Ok(()) => return Ok(dst),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e),
        }
    }
}

pub fn remove(args: RemoveArgs, ext: &str) {
    let path = local_file(args.file, ext);
    std::fs::remove_file(&path).unwrap_or_else(|e| fail(e));
    if args.json {
        println!("{}", json!({"removed":path}))
    } else {
        println!("Removed {}", printable(path.display()))
    }
}

#[cfg(feature = "modrinth")]
#[derive(Args, Debug, Clone)]
pub struct UpdateArgs {
    /// Local file identified using its SHA-1 hash
    #[arg(long, help = "Local file to manage")]
    file: PathBuf,
    #[arg(long, help = "Filter results by Minecraft version", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions))]
    game_version: String,
    #[arg(long, help = "Filter results by mod loader", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::modrinth_loaders))]
    loader: Option<String>,
    /// Check for an update without changing files
    #[arg(
        long,
        help = "Only report whether an update is available; do not install it"
    )]
    check: bool,
    #[arg(short = 'j', long, help = "Print results as JSON")]
    json: bool,
}

#[cfg(feature = "modrinth")]
pub async fn update(args: UpdateArgs, ext: &str) {
    use crate::cli::text::sanitize;
    use rmlib::extra::modrinth::{
        VersionFilters, VersionType, compatible_loaders, hash, prefer_loader, version,
    };
    let path = local_file(args.file, ext);
    let digest = hash::sha1_file(&path).unwrap_or_else(|e| fail(e));
    let old = version::get_version_by_hash(&digest)
        .await
        .unwrap_or_else(|e| fail(e));
    let loader = args
        .loader
        .or_else(|| (old.loaders.len() == 1).then(|| old.loaders[0].clone()));
    if ext == ".jar" && loader.is_none() {
        fail("specify --loader to choose a compatible mod")
    }
    let filters = VersionFilters {
        game_versions: Some(vec![args.game_version]),
        loaders: loader.as_deref().map(compatible_loaders),
        version_type: Some(VersionType::Release),
    };
    let releases = version::get_project_versions(&old.project_id, &filters)
        .await
        .unwrap_or_else(|e| fail(e));
    let mut releases = version::filter_versions(&releases, &filters);
    releases.retain(|v| v.project_id == old.project_id);
    let mut latest = releases
        .iter()
        .max_by(|a, b| a.date_published.cmp(&b.date_published))
        .unwrap_or_else(|| fail("no compatible release found"));
    if let Some(loader) = &loader {
        latest = prefer_loader(&releases, latest, loader);
    }
    let available = latest.id != old.id && latest.date_published > old.date_published;
    let applied = available && !args.check;
    if applied {
        let file = latest
            .primary_file()
            .filter(|f| f.filename.ends_with(ext))
            .unwrap_or_else(|| fail("no compatible primary file"));
        let expected = file
            .hashes
            .sha512
            .as_deref()
            .unwrap_or_else(|| fail("missing SHA-512 digest"));
        let dir = tempfile::tempdir_in(path.parent().unwrap_or_else(|| Path::new(".")))
            .unwrap_or_else(|e| fail(e));
        let staged = dir.path().join("download");
        rmlib::extra::modrinth::download_to_sha512(&file.url, &staged, expected)
            .await
            .unwrap_or_else(|e| fail(e));
        if hash::sha1_file(&path).unwrap_or_else(|e| fail(e)) != digest {
            fail("file changed during download")
        }
        backup(&path).unwrap_or_else(|e| fail(format!("cannot create backup: {e}")));
        std::fs::rename(staged, &path).unwrap_or_else(|e| fail(e));
    }
    if args.json {
        println!(
            "{}",
            json!({"available":available,"updated":applied,"current":old.version_number,"latest":latest.version_number})
        )
    } else {
        let status = if applied {
            "Updated"
        } else if available {
            "Update available"
        } else {
            "Up to date"
        };
        println!(
            "{status} (installed {}, latest {})",
            sanitize(&old.version_number),
            sanitize(&latest.version_number)
        )
    }
}
