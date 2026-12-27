use clap::Args;
use musutils::types::Status;
use rmlib::extra::curseforge::{CurseForge, LOADERS, Project, ProjectClass};

use super::output;

#[derive(Args, Debug)]
pub struct ProjectArgs {
    #[arg(
        value_name = "ID_OR_SLUG",
        help = "Project number or the name in its address"
    )]
    pub id_or_slug: String,

    #[arg(
        short = 't',
        long,
        value_enum,
        value_name = "TYPE",
        help = "Its type, if projects of several types have this name"
    )]
    pub r#type: Option<super::ProjectKind>,

    #[arg(long, help = "Also show the whole description")]
    pub description: bool,
}

/// The newest first, each once.
pub fn versions(project: &Project) -> Vec<&str> {
    let mut seen = Vec::new();
    for index in &project.latest_files_indexes {
        if !seen.contains(&index.game_version.as_str()) {
            seen.push(index.game_version.as_str());
        }
    }
    seen
}

pub async fn handle(client: &CurseForge, args: ProjectArgs, json: bool) {
    let class = args.r#type.map(Into::into);
    let found = client.find_project(&args.id_or_slug, class).await;
    let project = found.unwrap_or_else(|e| output::fail(e));
    if json {
        return output::json(&project);
    }
    let line = musutils::types::line::draw_auto_colored('=', 35, musutils::color::Colors::Yellow);
    println!("{line}");
    println!(
        "{} {} ({})",
        Status::Ok.as_auto_colored_str(),
        output::one_line(&project.name),
        output::one_line(&project.slug)
    );
    println!("{line}");
    let has = |number: u32| {
        let mut indexes = project.latest_files_indexes.iter();
        indexes.any(|index| index.mod_loader == Some(number))
    };
    let loaders = LOADERS.iter().filter(|(_, number)| has(*number));
    let loaders: Vec<&str> = loaders.map(|(name, _)| *name).collect();
    let authors: Vec<&str> = project.authors.iter().map(|a| a.name.as_str()).collect();
    let launchers = match project.allow_mod_distribution {
        Some(false) => "not allowed by the author, only a browser",
        _ => "allowed",
    };
    for (label, value) in [
        ("id:          ", project.id.to_string()),
        (
            "type:        ",
            project.class().map_or("other", ProjectClass::as_str).into(),
        ),
        ("authors:     ", authors.join(", ")),
        ("downloads:   ", project.download_count.to_string()),
        ("updated:     ", project.date_modified.clone()),
        ("loaders:     ", loaders.join(", ")),
        ("game vers:   ", versions(&project).join(", ")),
        ("page:        ", project.links.website_url.clone()),
        ("launchers:   ", launchers.into()),
        ("description: ", project.summary.clone()),
    ] {
        if !value.is_empty() {
            let note = Status::Note.as_auto_colored_str();
            println!("{note} {label}{}", output::one_line(&value));
        }
    }
    println!("{line}");
    if args.description {
        let html = client.description(project.id).await;
        let html = html.unwrap_or_else(|e| output::fail(e));
        println!("{}", crate::cli::html::text(&html).join("\n"));
    }
}
