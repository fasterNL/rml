use clap::Args;

use rmlib::extra::modrinth::dto::VersionFilters;
use rmlib::extra::modrinth::{project, version};

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct DepsArgs {
    #[arg(help = "Project ID or slug")]
    pub project_id: String,

    #[arg(
        long = "version",
        value_name = "VERSION_ID",
        help = "Show dependencies of this specific version only"
    )]
    pub version_id: Option<String>,

    #[arg(
        long = "game-version",
        visible_alias = "mc",
        value_name = "VER",
        help = "Filter by Minecraft version",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub minecraft_version: Option<String>,

    #[arg(long, value_name = "LOADER", help = "Filter by mod loader", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::modrinth_loaders))]
    pub loader: Option<String>,

    #[arg(
        long = "version-type",
        value_enum,
        value_name = "TYPE",
        help = "release | beta | alpha"
    )]
    pub version_type: Option<super::ReleaseType>,
}

pub async fn handler(args: DepsArgs, json: bool) {
    let version_type = args.version_type.map(Into::into);

    let deps = if let Some(vid) = &args.version_id {
        match version::get_version(vid).await {
            Ok(v) => v
                .dependencies
                .into_iter()
                .map(|d| rmlib::extra::modrinth::dto::Dependency {
                    version_id: d.version_id,
                    project_id: d.project_id,
                    file_name: d.file_name,
                    dependency_type: d.dependency_type,
                })
                .collect::<Vec<_>>(),
            Err(e) => {
                crate::cli::fail(e);
            }
        }
    } else {
        let project_id = match project::get_project(&args.project_id).await {
            Ok(p) => p.id,
            Err(e) => {
                crate::cli::fail(e);
            }
        };
        let filters = VersionFilters {
            game_versions: args.minecraft_version.clone().map(|v| vec![v]),
            loaders: args
                .loader
                .as_deref()
                .map(rmlib::extra::modrinth::compatible_loaders),
            version_type,
        };
        match project::get_project_dependencies_filtered(&project_id, &filters).await {
            Ok(d) => d,
            Err(e) => {
                crate::cli::fail(e);
            }
        }
    };

    if json {
        match serde_json::to_string_pretty(&deps) {
            Ok(s) => println!("{s}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    if deps.is_empty() {
        println!("no dependencies.");
        return;
    }

    println!("\n--- {} dependency entr(y/ies) ---", deps.len());
    for d in &deps {
        println!(
            "- [{}] project: {}, version: {}",
            sanitize(&d.dependency_type),
            sanitize(d.project_id.as_deref().unwrap_or("-")),
            sanitize(d.version_id.as_deref().unwrap_or("-"))
        );
    }
    println!();
}
