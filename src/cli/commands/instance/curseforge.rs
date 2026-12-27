//! Modpacks of CurseForge for `rml instance install`, `upgrade` and `repair`.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use musutils::types::Status;
use rmlib::extra::curseforge::{CurseForge, CurseForgeError, Project, ProjectFile};
use rmlib::extra::instances::{
    Instances, PackError, download_curseforge_pack, find_curseforge_pack,
};

use super::online::{Downloaded, fail};
use crate::cli::commands::curseforge::{again, key, output};
use crate::cli::commands::modrinth::ReleaseType;
use crate::cli::text::sanitize;

fn client() -> CurseForge {
    key::client().unwrap_or_else(|e| crate::cli::fail(e))
}

async fn download(
    client: &CurseForge,
    project: &Project,
    file: &ProjectFile,
    downloads: Option<&Path>,
) -> Downloaded {
    eprintln!(
        "{}: downloading {}",
        Status::Task.for_stderr(),
        sanitize(&file.file_name)
    );
    let dir = tempfile::tempdir().unwrap_or_else(|e| crate::cli::fail(e));
    match download_curseforge_pack(client, project, file, dir.path(), downloads).await {
        Ok(archive) => Downloaded::at(archive, dir),
        Err(e) => {
            drop(dir);
            if let PackError::CurseForge(CurseForgeError::Blocked(_)) = e {
                fail(format!(
                    "{e}\nget it from this page, then run `{}`",
                    again()
                ));
            }
            fail(e)
        }
    }
}

pub async fn find(
    pack: &str,
    wanted: Option<&str>,
    channel: ReleaseType,
    downloads: Option<&Path>,
) -> Downloaded {
    let client = client();
    let found = find_curseforge_pack(&client, pack, wanted, channel.into()).await;
    let (project, file) = found.unwrap_or_else(|e| fail(e));
    download(&client, &project, &file, downloads).await
}

pub async fn install(
    instances: &Instances,
    args: &super::install::InstallArgs,
    archive: &Path,
    downloaded: Option<Downloaded>,
    downloads: Option<PathBuf>,
) {
    let client = client();
    let (name, downloads) = (args.name.as_deref(), downloads.as_deref());
    if args.check {
        let preview = instances.preview_curseforge(&client, archive, downloads);
        let preview = preview.await;
        drop(downloaded);
        let preview = preview.unwrap_or_else(|e| fail(e));
        return super::preview::print(&preview, name, args.json);
    }
    let show_progress = std::io::stderr().is_terminal();
    let result = instances
        .import_curseforge(&client, archive, name, downloads, |done, total| {
            if show_progress {
                eprint!("\rpack files: {done}/{total}");
                if done == total {
                    eprintln!();
                }
            }
        })
        .await;
    drop(downloaded);
    let done = result.unwrap_or_else(|e| fail(format!("modpack installation failed: {e}")));
    for left_out in &done.left_out {
        let left_out = sanitize(&left_out.to_string());
        eprintln!("{}: left out {left_out}", Status::Warn.for_stderr());
    }
    let name = sanitize(&done.instance.name);
    println!(
        "{}: created '{name}' ({}) with {} pack files; start it with `rml run`",
        Status::Ok.as_colored_str(),
        super::summary(&done.instance),
        done.files
    );
    output::tell_blocked(&done.blocked, &super::finish(&name));
}

/// The version that `upgrade` takes; `None` if there is no newer one.
pub async fn update(
    instances: &Instances,
    name: &str,
    wanted: Option<&str>,
    channel: ReleaseType,
    downloads: Option<&Path>,
) -> Option<Downloaded> {
    let client = client();
    let found = instances
        .curseforge_update(&client, name, channel.into())
        .await
        .unwrap_or_else(|e| fail(e));
    if let Some(wanted) = wanted {
        let id = found.project.id.to_string();
        let file = find_curseforge_pack(&client, &id, Some(wanted), channel.into()).await;
        let (project, file) = file.unwrap_or_else(|e| fail(e));
        return Some(download(&client, &project, &file, downloads).await);
    }
    if let Some(later) = &found.later_minecraft {
        eprintln!(
            "{}: there is {} for Minecraft {}: --version {} takes it",
            Status::Inf.for_stderr(),
            sanitize(&later.display_name),
            sanitize(&later.minecraft_versions().join(", ")),
            later.id
        );
    }
    let Some(file) = &found.update else {
        println!(
            "'{name}' has {}; there is no newer {} for Minecraft {}",
            sanitize(&found.current.display_name),
            super::online::kinds(channel.into()),
            sanitize(&found.minecraft)
        );
        return None;
    };
    Some(download(&client, &found.project, file, downloads).await)
}
