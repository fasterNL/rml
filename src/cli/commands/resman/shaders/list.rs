use super::CommonArgs;
use crate::cli::text::{printable, sanitize};
use clap::Args;
#[derive(Args, Debug, Clone)]
pub struct ListArgs {
    #[command(flatten)]
    pub common: CommonArgs,
}
pub async fn handler(args: ListArgs) {
    let dir = match super::resolve_dir(&args.common) {
        Ok(x) => x,
        Err(e) => crate::cli::fail(e),
    };
    let p = match super::priority(&args.common) {
        Ok(x) => x,
        Err(e) => crate::cli::fail(e),
    };
    let fb = if args.common.skip {
        rmlib::extra::resman::shaders::FallbackPolicy::Skip
    } else {
        Default::default()
    };
    let list = match rmlib::extra::resman::shaders::scan_priority_dir(&dir, &p, &fb).await {
        Ok(x) => x,
        Err(e) => crate::cli::fail(e),
    };
    if args.common.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&list).unwrap_or_default()
        )
    } else if list.is_empty() {
        println!("no shaders found.")
    } else {
        println!("{:<32} {:<8} {:>12} PATH", "SHADER", "STATE", "SIZE");
        for i in list {
            println!(
                "{:<32} {:<8} {:>12} {}",
                sanitize(&i.filename),
                if i.enabled { "enabled" } else { "disabled" },
                i.size,
                printable(i.path.display())
            )
        }
    }
}
