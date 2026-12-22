use super::CommonArgs;
use clap::Args;
use std::path::PathBuf;
#[derive(Args, Debug, Clone)]
pub struct InfoArgs {
    #[arg(add = clap_complete::engine::ArgValueCompleter::new(
        crate::cli::completion::installed_shaders
    ))]
    pub name: Option<String>,
    #[arg(long, value_name = "PATH")]
    pub file: Option<PathBuf>,
    #[command(flatten)]
    pub common: CommonArgs,
}
pub async fn handler(args: InfoArgs) {
    let dir = match super::resolve_dir(&args.common) {
        Ok(x) => x,
        Err(e) => crate::cli::fail(e),
    };
    let path = if let Some(p) = args.file {
        musutils::fs::expand(p)
    } else {
        let n = args.name.unwrap_or_else(|| {
            crate::cli::fail("shader name is required when --file is not given")
        });
        match rmlib::extra::resman::shaders::scan_dir(&dir) {
            Ok(v) => match v.into_iter().find(|x| x.filename == n) {
                Some(i) => i.path,
                None => crate::cli::fail(format!("shader not found: {n}")),
            },
            Err(e) => crate::cli::fail(e),
        }
    };
    let pr = match super::priority(&args.common) {
        Ok(x) => x,
        Err(e) => crate::cli::fail(e),
    };
    let fb = if args.common.skip {
        rmlib::extra::resman::shaders::FallbackPolicy::Skip
    } else {
        Default::default()
    };
    match rmlib::extra::resman::shaders::info_priority(&path, &pr, &fb).await {
        Ok(Some(i)) => println!("{}", serde_json::to_string_pretty(&i).unwrap_or_default()),
        Ok(None) => println!("null"),
        Err(e) => crate::cli::fail(e),
    }
}
