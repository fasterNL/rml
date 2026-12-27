use clap::Args;
use musutils::types::Status;
use rmlib::extra::curseforge::CurseForge;

use super::output;

#[derive(Args, Debug)]
pub struct FileArgs {
    #[arg(
        value_name = "ID_OR_SLUG",
        help = "Project number or the name in its address"
    )]
    pub id_or_slug: String,

    #[arg(help = "Number of the file, see `rml curseforge files`")]
    pub file: u32,

    #[arg(
        short = 't',
        long,
        value_enum,
        value_name = "TYPE",
        help = "Its type, if projects of several types have this name"
    )]
    pub r#type: Option<super::ProjectKind>,
}

pub async fn handle(client: &CurseForge, args: FileArgs, json: bool) {
    let class = args.r#type.map(Into::into);
    let found = client.find_project(&args.id_or_slug, class).await;
    let project = found.unwrap_or_else(|e| output::fail(e));
    let file = client.file(project.id, args.file).await;
    let file = file.unwrap_or_else(|e| output::fail(e));
    if json {
        return output::json(&file);
    }
    let ids: Vec<u32> = file.dependencies.iter().map(|d| d.mod_id).collect();
    let needed = client.projects(&ids).await;
    let needed = needed.unwrap_or_else(|e| output::fail(e));
    let changes = client.changelog(project.id, file.id).await;
    let changes = changes.unwrap_or_else(|e| output::fail(e));

    let ok = Status::Ok.as_auto_colored_str();
    println!(
        "{ok} {}: {}",
        output::one_line(&project.name),
        output::one_line(&file.display_name)
    );
    let from = match project.download_url(&file) {
        Some(_) => "a launcher or a browser",
        None => "only a browser, the author does not let launchers",
    };
    for (label, value) in [
        ("file:      ", file.file_name.clone()),
        ("for:       ", super::files::about(&file)),
        ("date:      ", file.file_date.clone()),
        ("size:      ", format!("{} bytes", file.file_length)),
        ("sha1:      ", file.sha1().unwrap_or_default()),
        ("page:      ", project.file_page(file.id)),
        ("download:  ", from.to_string()),
    ] {
        let note = Status::Note.as_auto_colored_str();
        println!("{note} {label}{}", output::one_line(&value));
    }
    for dependency in &file.dependencies {
        let found = needed.iter().find(|p| p.id == dependency.mod_id);
        let name = found.map_or("unknown", |p| p.name.as_str());
        let (kind, id) = (dependency.as_str(), dependency.mod_id);
        println!("- {kind}: {} ({id})", output::one_line(name));
    }
    let changes = crate::cli::html::text(&changes);
    if !changes.is_empty() {
        println!("\n{}", changes.join("\n"));
    }
}
