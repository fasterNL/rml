use clap::Args;

use rmlib::extra::modrinth::dto::VersionFilters;
use rmlib::extra::modrinth::version;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct VersionsArgs {
    #[arg(help = "Project ID or slug")]
    pub project_id: String,

    #[arg(
        long = "game-version",
        value_name = "VER",
        help = "Filter results by Minecraft version",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub game_version: Vec<String>,

    #[arg(long, value_name = "LOADER", help = "Filter results by mod loader", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::modrinth_loaders))]
    pub loader: Vec<String>,

    #[arg(
        long = "version-type",
        alias = "type",
        value_enum,
        value_name = "TYPE",
        help = "release | beta | alpha"
    )]
    pub version_type: Option<super::ReleaseType>,
}

pub async fn handler(args: VersionsArgs, json: bool) {
    let project_id = match rmlib::extra::modrinth::project::get_project(&args.project_id).await {
        Ok(p) => p.id,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    let version_type = args.version_type.map(Into::into);

    let filters = VersionFilters {
        game_versions: if args.game_version.is_empty() {
            None
        } else {
            Some(args.game_version)
        },
        loaders: if args.loader.is_empty() {
            None
        } else {
            Some(args.loader)
        },
        version_type,
    };

    let list = match version::get_project_versions(&project_id, &filters).await {
        Ok(v) => v,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    let list = version::filter_versions(&list, &filters);
    if json {
        match serde_json::to_string_pretty(&list) {
            Ok(s) => println!("{s}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    if list.is_empty() {
        println!("no versions matched.");
        return;
    }

    println!("\n--- {} version(s) ---", list.len());
    for v in &list {
        println!(
            "- {} [{}] {} — mc: {}, loaders: {}",
            sanitize(&v.version_number),
            sanitize(&v.version_type),
            sanitize(&v.id),
            sanitize(&v.game_versions.join(",")),
            sanitize(&v.loaders.join(","))
        );
    }
    println!();
}
