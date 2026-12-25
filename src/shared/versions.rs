//! What is installed of Minecraft and the mod loaders.

use std::path::Path;

use super::text::sanitize;

/// Ids of the versions in `dir`, the newest first as far as the numbers tell.
pub fn installed(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let id = entry.file_name().into_string().ok()?;
            entry
                .path()
                .join(format!("{id}.json"))
                .is_file()
                .then_some(id)
        })
        .collect();
    found.sort_by_cached_key(|id| std::cmp::Reverse(numbers(id)));
    found
}

/// What versions are ordered by.
pub fn numbers(id: &str) -> (Vec<u32>, String) {
    let parts = id.split(|c: char| !c.is_ascii_digit());
    let numbers = parts.filter_map(|p| p.parse().ok()).collect();
    (numbers, id.to_string())
}

/// Releases of `loader` installed for this Minecraft version.
pub fn releases(versions: &Path, loader: &str, id: &str) -> Vec<String> {
    let dir = versions.join("modloaders").join(loader).join(id);
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            // Fabric and Quilt keep a file, NeoForge a directory with one
            match name.strip_suffix(".json") {
                Some(release) => Some(release.to_string()),
                None => entry
                    .path()
                    .join(format!("{name}.json"))
                    .is_file()
                    .then_some(name),
            }
        })
        .collect()
}

pub fn installed_loaders(versions: &Path, id: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (loader, title) in [
        ("fabric", "Fabric"),
        ("quilt", "Quilt"),
        ("neoforge", "NeoForge"),
    ] {
        for release in releases(versions, loader, id) {
            found.push(sanitize(&format!("{title} {release}")));
        }
    }
    found.sort();
    found
}
