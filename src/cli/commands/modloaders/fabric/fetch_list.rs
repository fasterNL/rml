use clap::Args;
use rmlib::extra::fabric::fetch_list;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct FetchListArgs {
    #[arg(add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::installed_versions))]
    pub version_id: String,

    #[arg(short, long, default_value_t = 1,value_parser=clap::value_parser!(u32).range(1..),help="Page number (1-based)")]
    pub page: u32,

    #[arg(short, long, default_value_t = 10,value_parser=clap::value_parser!(u32).range(1..), help = "Maximum number of results to return")]
    pub count: u32,

    #[arg(short, long, help = "Print results as JSON")]
    pub json: bool,
}

pub async fn handler(args: FetchListArgs) {
    let all_versions = match fetch_list(&args.version_id).await {
        Ok(v) => v,
        Err(e) => {
            crate::cli::fail(format_args!("failed to fetch versions: {}", e));
        }
    };
    let paged_versions = musutils::vec::get_page(&all_versions, args.page - 1, args.count);

    if args.json {
        match serde_json::to_string_pretty(&paged_versions) {
            Ok(out) => println!("{out}"),
            Err(e) => crate::cli::fail(format_args!("failed to serialize versions: {}", e)),
        }
    } else {
        if paged_versions.is_empty() {
            println!("no versions available on page {}.", args.page);
            return;
        }

        println!(
            "\n--- fabric loader versions for {} (page {}, items: {}) ---",
            args.version_id,
            args.page,
            paged_versions.len()
        );

        for version in &paged_versions {
            println!("- {}", sanitize(version));
        }

        println!();
    }
}
