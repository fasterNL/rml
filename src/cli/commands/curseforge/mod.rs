mod categories;
mod file;
mod files;
mod identify;
mod install;
pub mod key;
pub mod output;
pub mod project;
mod search;

use std::path::PathBuf;

use clap::builder::{OsStringValueParser, TypedValueParser};
use clap::{Args, Subcommand, ValueEnum};
use rmlib::extra::curseforge::{ProjectClass, SearchSort, downloads_dir};

use super::modrinth::{ProjectKind, ReleaseType};

#[derive(Args, Debug)]
pub struct CurseforgeArgs {
    #[arg(short = 'j', long, global = true, help = "Output raw JSON")]
    pub json: bool,

    #[command(subcommand)]
    pub subcommand: CurseforgeCommands,
}

#[derive(Subcommand, Debug)]
pub enum CurseforgeCommands {
    /// Find projects by query and filters
    Search(search::SearchArgs),
    /// Show a project by its number or the name in its address
    Project(project::ProjectArgs),
    /// List the files of a project
    Files(files::FilesArgs),
    /// Show one file of a project with its dependencies and changes
    File(file::FileArgs),
    /// Find out which projects local files are from
    Identify(identify::IdentifyArgs),
    /// List the categories for a search
    Categories(categories::CategoriesArgs),
    /// Install the selected content
    Install(install::InstallArgs),
}

pub async fn handle(args: CurseforgeArgs) {
    let json = args.json;
    let client = key::client().unwrap_or_else(|e| crate::cli::fail(e));
    match args.subcommand {
        CurseforgeCommands::Search(args) => search::handle(&client, args, json).await,
        CurseforgeCommands::Project(args) => project::handle(&client, args, json).await,
        CurseforgeCommands::Files(args) => files::handle(&client, args, json).await,
        CurseforgeCommands::File(args) => file::handle(&client, args, json).await,
        CurseforgeCommands::Identify(args) => identify::handle(&client, args, json).await,
        CurseforgeCommands::Categories(args) => categories::handle(&client, args, json).await,
        CurseforgeCommands::Install(args) => install::handle(&client, args, json).await,
    }
}

impl From<ProjectKind> for ProjectClass {
    fn from(value: ProjectKind) -> Self {
        match value {
            ProjectKind::Mod => Self::Mod,
            ProjectKind::Modpack => Self::Modpack,
            ProjectKind::Resourcepack => Self::Resourcepack,
            ProjectKind::Shader => Self::Shader,
            ProjectKind::Datapack => Self::Datapack,
            ProjectKind::World => Self::World,
            ProjectKind::Plugin => Self::Plugin,
        }
    }
}

impl From<ReleaseType> for rmlib::extra::curseforge::ReleaseType {
    fn from(value: ReleaseType) -> Self {
        match value {
            ReleaseType::Release => Self::Release,
            ReleaseType::Beta => Self::Beta,
            ReleaseType::Alpha => Self::Alpha,
        }
    }
}

#[derive(ValueEnum, Debug, Clone, Copy)]
pub enum Sort {
    Relevance,
    Popularity,
    Downloads,
    Updated,
    Newest,
    Rating,
    Name,
    Author,
}

impl From<Sort> for SearchSort {
    fn from(value: Sort) -> Self {
        match value {
            Sort::Relevance => Self::Relevance,
            Sort::Popularity => Self::Popularity,
            Sort::Downloads => Self::Downloads,
            Sort::Updated => Self::Updated,
            Sort::Newest => Self::Newest,
            Sort::Rating => Self::Rating,
            Sort::Name => Self::Name,
            Sort::Author => Self::Author,
        }
    }
}

/// The command that runs now, with `--downloads`.
#[cfg(feature = "instances")]
pub fn again() -> String {
    let words = std::env::args_os().skip(1);
    let mut words: Vec<String> = words.map(|w| w.to_string_lossy().into()).collect();
    // Behind `--` it would be a name
    let options = words.iter().position(|w| w == "--").unwrap_or(words.len());
    if !words[..options]
        .iter()
        .any(|w| w.starts_with("--downloads"))
    {
        words.insert(options, "--downloads".into());
    }
    let words: Vec<String> = words.iter().map(|w| super::run::quoted(w)).collect();
    format!("rml {}", words.join(" "))
}

#[derive(Args, Debug, Clone, Default)]
pub struct DownloadsFlag {
    // Without `=` it would take the next word for the folder
    #[arg(
        long,
        value_name = "DIR",
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "",
        value_parser = OsStringValueParser::new().map(PathBuf::from),
        value_hint = clap::ValueHint::DirPath,
        help = "Where to look for CurseForge files that only a browser may download (default: the downloads folder)"
    )]
    pub downloads: Option<PathBuf>,
}

impl DownloadsFlag {
    pub fn dir(&self) -> Option<PathBuf> {
        let dir = match self.downloads.as_ref()? {
            dir if dir.as_os_str().is_empty() => downloads_dir(),
            dir => musutils::fs::expand(dir),
        };
        if !dir.is_dir() {
            crate::cli::fail(format!("{} is not a directory", dir.display()));
        }
        Some(dir)
    }
}
