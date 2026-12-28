use std::process::Stdio;

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;

use crate::cli::text::printable;

#[derive(Args, Debug, Clone)]
pub struct OpenArgs {
    #[arg(
        help = "File name of the screenshot (default: the newest)",
        add = ArgValueCompleter::new(crate::cli::completion::screenshot_names)
    )]
    pub name: Option<String>,

    #[command(flatten)]
    pub target: super::Target,
}

pub fn handle(args: OpenArgs) {
    let (screenshots, label) = super::open_target(&args.target);
    let shot = match &args.name {
        Some(name) => screenshots.find(name),
        None => match screenshots.list() {
            Ok(list) => match list.into_iter().next() {
                Some(newest) => Ok(newest),
                None => crate::cli::fail(format!("no screenshots in {label}")),
            },
            Err(e) => Err(e),
        },
    }
    .unwrap_or_else(|e| crate::cli::fail(e));
    let opened = crate::cli::opener::command(&shot.path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !opened {
        eprintln!(
            "{}: could not open a viewer; the screenshot is here:",
            Status::Warn.for_stderr()
        );
        println!("{}", printable(shot.path.display()));
        std::process::exit(1);
    }
    println!(
        "{}: opened '{}'",
        Status::Ok.as_colored_str(),
        printable(shot.path.display())
    );
}
