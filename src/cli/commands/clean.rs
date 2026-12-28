use std::collections::BTreeMap;

use clap::Args;
use musutils::types::Status;
use rmlib::extra::instances::{
    CleanCategory, CleanDirs, CleanItem, CleanOptions, clean, plan_cleanup,
};

use crate::cli::text::printable;

/// More items of a category than this are only counted.
const LISTED: usize = 20;

#[derive(Args, Debug)]
pub struct CleanArgs {
    #[arg(
        long,
        conflicts_with = "yes",
        help = "Only show what would be removed (the default)"
    )]
    pub dry_run: bool,

    #[arg(short, long, help = "Remove the files")]
    pub yes: bool,

    #[arg(
        long,
        help = "Also remove versions and loaders that no instance uses (`rml run` may use them)"
    )]
    pub versions: bool,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

fn size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn print(items: &[CleanItem]) {
    let mut categories: BTreeMap<CleanCategory, Vec<&CleanItem>> = BTreeMap::new();
    for item in items {
        categories.entry(item.category).or_default().push(item);
    }
    for (category, items) in categories {
        let bytes = items.iter().map(|item| item.bytes).sum();
        println!("{category}: {} items, {}", items.len(), size(bytes));
        if items.len() <= LISTED {
            for item in items {
                println!("  {}\t{}", printable(item.path.display()), size(item.bytes));
            }
        }
    }
}

fn json_items(items: &[CleanItem]) -> Vec<serde_json::Value> {
    items
        .iter()
        .map(|item| {
            serde_json::json!({
                "category": item.category.as_str(),
                "path": item.path,
                "bytes": item.bytes,
            })
        })
        .collect()
}

pub fn handle(args: CleanArgs) {
    let instances = super::instance::instances();
    let dirs = CleanDirs::load().unwrap_or_else(|e| crate::cli::fail(e));
    let mut options = CleanOptions::default();
    options.versions = args.versions;
    let remove = args.yes && !args.dry_run;
    let (items, refused, failed) = if remove {
        let report = clean(&instances, &dirs, &options).unwrap_or_else(|e| crate::cli::fail(e));
        (report.removed, report.refused, report.failed)
    } else {
        let plan =
            plan_cleanup(&instances, &dirs, &options).unwrap_or_else(|e| crate::cli::fail(e));
        (plan.items, plan.refused, Vec::new())
    };
    let total = items.iter().map(|item| item.bytes).sum::<u64>();
    if args.json {
        let out = serde_json::json!({
            "dry_run": !remove,
            "total_bytes": total,
            "items": json_items(&items),
            "refused": refused
                .iter()
                .map(|(category, reason)| {
                    serde_json::json!({"category": category.as_str(), "reason": reason})
                })
                .collect::<Vec<_>>(),
            "failed": failed
                .iter()
                .map(|(path, error)| {
                    serde_json::json!({"path": path, "error": error.to_string()})
                })
                .collect::<Vec<_>>(),
        });
        println!("{out}");
    } else {
        for (category, reason) in &refused {
            eprintln!(
                "{}: {category} left alone: {}",
                Status::Warn.for_stderr(),
                printable(reason)
            );
        }
        for (path, error) in &failed {
            eprintln!(
                "{}: cannot remove {}: {}",
                Status::Err.for_stderr(),
                printable(path.display()),
                printable(error)
            );
        }
        print(&items);
        if items.is_empty() {
            println!("{}: nothing to remove", Status::Ok.as_colored_str());
        } else if remove {
            println!("{}: freed {}", Status::Ok.as_colored_str(), size(total));
        } else {
            println!(
                "{}: {} can be freed; nothing was removed, pass --yes to remove",
                Status::Inf.as_colored_str(),
                size(total)
            );
        }
    }
    if !failed.is_empty() {
        std::process::exit(1);
    }
}
