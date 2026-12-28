use clap::Args;

use rmlib::extra::modrinth::tag;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct TagsArgs {
    #[arg(
        help = "categories | loaders | game-versions | project-types",
        value_name = "KIND",
        value_enum
    )]
    pub kind: TagKind,
}

pub async fn handler(args: TagsArgs, json: bool) {
    match args.kind {
        TagKind::Categories => {
            let list = match tag::get_categories().await {
                Ok(l) => l,
                Err(e) => {
                    crate::cli::fail(e);
                }
            };
            if json {
                match serde_json::to_string_pretty(&list) {
                    Ok(s) => println!("{s}"),
                    Err(e) => crate::cli::fail(e),
                }
                return;
            }
            println!("\n--- {} categories ---", list.len());
            for c in &list {
                println!("- {} [{}]", sanitize(&c.name), sanitize(&c.project_type));
            }
            println!();
        }
        TagKind::Loaders => {
            let list = match tag::get_loaders().await {
                Ok(l) => l,
                Err(e) => {
                    crate::cli::fail(e);
                }
            };
            if json {
                match serde_json::to_string_pretty(&list) {
                    Ok(s) => println!("{s}"),
                    Err(e) => crate::cli::fail(e),
                }
                return;
            }
            println!("\n--- {} loaders ---", list.len());
            for l in &list {
                println!(
                    "- {} ({})",
                    sanitize(&l.name),
                    sanitize(&l.supported_project_types.join(", "))
                );
            }
            println!();
        }
        TagKind::GameVersions => {
            let list = match tag::get_game_versions().await {
                Ok(l) => l,
                Err(e) => {
                    crate::cli::fail(e);
                }
            };
            if json {
                match serde_json::to_string_pretty(&list) {
                    Ok(s) => println!("{s}"),
                    Err(e) => crate::cli::fail(e),
                }
                return;
            }
            println!("\n--- {} game versions ---", list.len());
            for v in &list {
                println!(
                    "- {} ({}, major: {})",
                    sanitize(&v.version),
                    sanitize(&v.version_type),
                    v.major
                );
            }
            println!();
        }
        TagKind::ProjectTypes => {
            let list = match tag::get_project_types().await {
                Ok(l) => l,
                Err(e) => {
                    crate::cli::fail(e);
                }
            };
            if json {
                match serde_json::to_string_pretty(&list) {
                    Ok(s) => println!("{s}"),
                    Err(e) => crate::cli::fail(e),
                }
                return;
            }
            for t in &list {
                println!("- {}", sanitize(t));
            }
        }
    }
}
#[derive(Debug, Clone, clap::ValueEnum)]
pub enum TagKind {
    Categories,
    Loaders,
    GameVersions,
    ProjectTypes,
}
