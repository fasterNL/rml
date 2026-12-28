use clap::Args;
use rmlib::extra::curseforge::{CurseForge, ProjectClass, SearchOptions};

use super::output;

#[derive(Args, Debug)]
pub struct SearchArgs {
    #[arg(help = "Search query")]
    pub query: Option<String>,

    #[arg(
        short = 't',
        long,
        value_name = "TYPE",
        value_enum,
        help = "mod | modpack | resourcepack | shader | datapack | world | plugin"
    )]
    pub r#type: Option<super::ProjectKind>,

    #[arg(
        long = "game-version",
        value_name = "VER",
        help = "Filter by Minecraft version, up to 4 of them",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub game_version: Vec<String>,

    #[arg(
        long,
        value_name = "LOADER",
        requires = "game_version",
        help = "Filter by mod loader, together with a Minecraft version",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::curseforge_loaders)
    )]
    pub loader: Vec<String>,

    #[arg(
        long,
        value_name = "NUMBER",
        help = "Filter by category, see `rml curseforge categories`"
    )]
    pub category: Vec<u32>,

    #[arg(
        short = 'i',
        long,
        value_name = "INDEX",
        value_enum,
        help = "relevance | popularity | downloads | updated | newest | rating | name | author"
    )]
    pub index: Option<super::Sort>,

    #[arg(short = 'p', long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..), help = "Page number (1-based)")]
    pub page: u32,

    #[arg(
        short = 'c',
        long,
        default_value_t = 20,
        value_parser = clap::value_parser!(u32).range(1..=50),
        help = "Items per page (1..=50)"
    )]
    pub limit: u32,
}

pub async fn handle(client: &CurseForge, args: SearchArgs, json: bool) {
    let mut options = SearchOptions::default();
    options.query = args.query;
    options.class = args.r#type.map(Into::into);
    options.game_versions = args.game_version;
    options.loaders = args.loader;
    options.categories = args.category;
    options.sort = args.index.map(Into::into);
    options.page = Some(args.page);
    options.limit = Some(args.limit);
    let response = client.search(&options).await;
    let response = response.unwrap_or_else(|e| output::fail(format!("search failed: {e}")));
    if json {
        return output::json(&response);
    }
    if response.hits.is_empty() {
        println!("no results.");
        return;
    }
    println!(
        "\n--- curseforge search: {} results (page {}, {} per page) ---",
        response.total_hits, args.page, response.limit
    );
    for hit in &response.hits {
        println!(
            "- {} ({}) [{}] ↓{}",
            output::one_line(&hit.name),
            output::one_line(&hit.slug),
            hit.class().map_or("other", ProjectClass::as_str),
            hit.download_count
        );
        if !hit.summary.is_empty() {
            println!("    {}", output::one_line(&hit.summary));
        }
    }
    println!();
}
