use clap::Args;

use rmlib::extra::modrinth::{SearchOptions, search};

use super::output::one_line;
use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct SearchCliArgs {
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
        help = "Filter by Minecraft version",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub game_version: Vec<String>,

    #[arg(long, value_name = "LOADER", help = "Filter by mod loader", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::modrinth_loaders))]
    pub loader: Vec<String>,

    #[arg(long, value_name = "CATEGORY", help = "Filter by category")]
    pub category: Vec<String>,

    #[arg(
        long,
        value_name = "SIDE",
        value_enum,
        help = "client side: required | optional | unsupported | unknown"
    )]
    pub client_side: Option<super::Side>,

    #[arg(
        long,
        value_name = "SIDE",
        value_enum,
        help = "server side: required | optional | unsupported | unknown"
    )]
    pub server_side: Option<super::Side>,

    #[arg(
        short = 'i',
        long,
        value_name = "INDEX",
        value_enum,
        help = "relevance | downloads | follows | newest | updated"
    )]
    pub index: Option<super::Index>,

    #[arg(short = 'p', long, default_value_t = 1,value_parser=clap::value_parser!(u32).range(1..), help = "Page number (1-based)")]
    pub page: u32,

    #[arg(
        short = 'c',
        long,
        default_value_t = 20,value_parser=clap::value_parser!(u32).range(1..=100),
        help = "Items per page (1..=100)"
    )]
    pub limit: u32,
}

pub async fn handler(args: SearchCliArgs, json: bool) {
    let project_type = args.r#type.map(Into::into);
    let client_side = args.client_side.map(Into::into);
    let server_side = args.server_side.map(Into::into);
    let index = args.index.map(Into::into);
    let opts = SearchOptions {
        query: args.query.clone(),
        project_type,
        game_versions: args.game_version,
        loaders: args.loader,
        categories: args.category,
        client_side,
        server_side,
        index,
        page: Some(args.page),
        limit: Some(args.limit),
        offset: None,
    };

    let response = match search(&opts).await {
        Ok(r) => r,
        Err(e) => {
            crate::cli::fail(format_args!("search failed: {}", e));
        }
    };

    if json {
        match serde_json::to_string_pretty(&response) {
            Ok(s) => println!("{s}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    if response.hits.is_empty() {
        println!("no results.");
        return;
    }
    println!(
        "\n--- modrinth search: {} results (page {}, {} per page) ---",
        response.total_hits, args.page, response.limit
    );
    for hit in &response.hits {
        println!(
            "- {} ({}) [{}] ↓{} ♥{}",
            sanitize(&hit.title),
            sanitize(&hit.slug),
            sanitize(&hit.project_type),
            hit.downloads,
            hit.follows
        );
        if !hit.description.is_empty() {
            println!("    {}", one_line(&hit.description));
        }
    }
    println!();
}
