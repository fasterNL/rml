use clap::Parser;

pub(crate) mod commands;
pub mod completion;
#[cfg(any(feature = "instances", feature = "resman-screenshots"))]
pub(crate) mod date;
mod handler;
#[cfg(any(feature = "ely", feature = "resman-screenshots"))]
pub(crate) mod opener;
pub mod pipe;
mod preflight;

pub use handler::handle_cli;

#[derive(Parser)]
#[command(author, disable_version_flag = true, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<commands::Commands>,

    #[arg(short = 'V', long = "version", help="Show versions and enabled modules", action = clap::ArgAction::SetTrue)]
    pub version: bool,
}

/// Takes the directories named by `RML_*_PATH` over those of `paths.json`.
pub fn apply_path_environment() {
    let read = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(musutils::fs::expand)
    };
    rmlib::core::config::set_path_overrides(rmlib::core::config::PathOverrides {
        versions: read("RML_VERSIONS_PATH"),
        libs: read("RML_LIBS_PATH"),
        assets: read("RML_ASSETS_PATH"),
        auth: read("RML_AUTH_PATH"),
        runtime: read("RML_RUNTIME_PATH"),
        instances: read("RML_INSTANCES_PATH"),
    });
}

pub fn fail(error: impl std::fmt::Display) -> ! {
    eprintln!("error: {error}");
    std::process::exit(1)
}
#[test]
fn clap_schema() {
    use clap::CommandFactory;
    Cli::command().debug_assert();
}

#[cfg(feature = "ely")]
#[test]
fn ely_browser_login_needs_no_password() {
    use clap::Parser;
    assert!(Cli::try_parse_from(["rml", "login", "ely", "--browser"]).is_ok());
}
