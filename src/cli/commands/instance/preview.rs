//! What `--check` of `import` and `install` prints.

use rmlib::extra::instances::ImportPreview;
use serde_json::json;

use crate::cli::text::sanitize;

/// `name` is the one given on the command line, instead of that of the source.
pub fn print(preview: &ImportPreview, name: Option<&str>, as_json: bool) {
    let name = name.unwrap_or(&preview.name);
    let loader = preview.loader.as_ref();
    if as_json {
        let out = json!({
            "name": name,
            "minecraft": preview.minecraft,
            "loader": loader.map(|(loader, version)| json!({"id": loader.id(), "version": version})),
            "files": preview.files.iter().map(|f| json!({
                "path": f.path, "size": f.size, "download": f.download, "optional": f.optional,
            })).collect::<Vec<_>>(),
            "skipped": preview.skipped.iter().map(ToString::to_string).collect::<Vec<_>>(),
        });
        println!("{out}");
        return;
    }
    let loader = loader
        .map(|(loader, version)| format!(", {} {}", loader.id(), sanitize(version)))
        .unwrap_or_default();
    println!(
        "{}: Minecraft {}{loader}",
        sanitize(name),
        sanitize(&preview.minecraft)
    );
    for file in &preview.files {
        let how = if file.download { "download" } else { "copy" };
        let optional = if file.optional { " (optional)" } else { "" };
        println!("  {how:<8} {}{optional}", sanitize(&file.path));
    }
    for skipped in &preview.skipped {
        println!("  left out {}", sanitize(&skipped.to_string()));
    }
    let downloads = preview.files.iter().filter(|f| f.download).count();
    println!(
        "{} files, {downloads} to download; nothing was changed",
        preview.files.len()
    );
}
