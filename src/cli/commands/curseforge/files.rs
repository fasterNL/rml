use clap::Args;
use rmlib::extra::curseforge::{CurseForge, FileFilters, ProjectFile};

use super::output;

#[derive(Args, Debug)]
pub struct FilesArgs {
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

    #[arg(
        long = "game-version",
        value_name = "VER",
        help = "Filter results by Minecraft version",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub game_version: Option<String>,

    #[arg(
        long,
        value_name = "LOADER",
        help = "Filter results by mod loader",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::curseforge_loaders)
    )]
    pub loader: Vec<String>,

    #[arg(
        long = "version-type",
        value_enum,
        value_name = "TYPE",
        default_value = "alpha",
        help = "Least stable releases to show: release | beta | alpha"
    )]
    pub version_type: super::ReleaseType,

    #[arg(
        short = 'c',
        long,
        default_value_t = 20,
        help = "How many of the newest to show"
    )]
    pub limit: usize,
}

/// `[release] 1.21.1, fabric`
pub fn about(file: &ProjectFile) -> String {
    let mut fits = file.minecraft_versions();
    fits.extend(file.loaders());
    format!(
        "[{}] {}",
        file.channel().as_str(),
        output::one_line(&fits.join(", "))
    )
}

pub async fn handle(client: &CurseForge, args: FilesArgs, json: bool) {
    let class = args.r#type.map(Into::into);
    let found = client.find_project(&args.id_or_slug, class).await;
    let project = found.unwrap_or_else(|e| output::fail(e));
    let mut filters = FileFilters::default();
    filters.game_version = args.game_version;
    filters.loaders = args.loader;
    filters.channel = args.version_type.into();
    let files = client.project_files(project.id, &filters).await;
    let mut files = files.unwrap_or_else(|e| output::fail(e));
    let all = files.len();
    files.truncate(args.limit);
    if json {
        return output::json(&files);
    }
    if files.is_empty() {
        println!("no files.");
        return;
    }
    for file in &files {
        let day = file.file_date.split('T').next().unwrap_or_default();
        println!(
            "{}\t{}\t{}\t{}",
            file.id,
            output::one_line(day),
            output::one_line(&file.file_name),
            about(file)
        );
    }
    if all > files.len() {
        eprintln!("{} of {all} files; --limit shows more", files.len());
    }
}
