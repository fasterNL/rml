use clap::Args;
use rmlib::core::{
    types::VersionType,
    version::{fetch_list, sort_by_type, strip_version},
};

use crate::cli::text::sanitize_lines;

#[derive(Args, Debug)]
pub struct FetchListArgs {
    #[arg(
        short,
        long = "version-type",
        alias = "type",
        value_enum,
        help = "Minecraft version category"
    )]
    pub r#type: Option<VersionType>,

    #[arg(short, long, default_value_t = 1,value_parser=clap::value_parser!(u32).range(1..),help="Page number (1-based)")]
    pub page: u32,

    #[arg(short, long, default_value_t = 10,value_parser=clap::value_parser!(u32).range(1..), help = "Maximum number of results to return")]
    pub count: u32,

    #[arg(short, long, help = "Print results as JSON")]
    pub json: bool,

    #[arg(long, help = "Include 'id' field in the output")]
    pub show_id: bool,

    #[arg(long, help = "Include 'releaseTime' field in the output")]
    pub show_release_time: bool,

    #[arg(long, help = "Include 'time' field in the output")]
    pub show_time: bool,

    #[arg(long, help = "Include 'type' field in the output")]
    pub show_type: bool,

    #[arg(long, help = "Include 'url' field in the output")]
    pub show_url: bool,
}

#[allow(clippy::too_many_arguments)]
pub async fn handle(
    version_type: Option<VersionType>,
    page: u32,
    count: u32,
    json: bool,
    id: bool,
    release_time: bool,
    time: bool,
    r#type: bool,
    url: bool,
) {
    let all_versions = match fetch_list().await {
        Ok(v) => v,
        Err(e) => {
            crate::cli::fail(format_args!("failed to fetch versions: {}", e));
        }
    };
    let filtered_versions = match version_type {
        Some(t) => sort_by_type(&all_versions, t),
        None => all_versions,
    };
    let paged_versions = musutils::vec::get_page(&filtered_versions, page - 1, count);
    let striped_versions = strip_version(&paged_versions, id, release_time, time, r#type, url);

    if json {
        match serde_json::to_string_pretty(&striped_versions) {
            Ok(out) => println!("{out}"),
            Err(e) => crate::cli::fail(format_args!("failed to serialize versions: {}", e)),
        }
    } else {
        if striped_versions.is_empty() {
            println!("no versions available on page {}.", page);
            return;
        }
        println!(
            "\n--- versions list (page {}, items: {}) ---",
            page,
            striped_versions.len()
        );
        match musutils::vec::json_as_table(&striped_versions) {
            Ok(table) => println!("{}", sanitize_lines(&table)),
            Err(_) => musutils::vec::print_json_as_table(&striped_versions),
        }

        println!();
    }
}
