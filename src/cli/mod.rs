use clap::Parser;

pub(crate) mod commands;
pub mod completion;
#[cfg(any(feature = "instances", feature = "resman-screenshots"))]
pub(crate) mod date;
mod handler;
#[cfg(any(feature = "ely", feature = "gui", feature = "resman-screenshots"))]
pub(crate) mod opener;
pub mod pipe;
pub(crate) mod powershell;
mod preflight;
pub(crate) mod text;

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
        servers: read("RML_SERVERS_PATH"),
    });
}

/// The variables that give a child `rml` the same directories.
#[cfg(any(feature = "tui", feature = "gui", feature = "server"))]
pub fn path_env(
    over: rmlib::core::config::PathOverrides,
) -> Vec<(&'static str, std::path::PathBuf)> {
    [
        ("RML_VERSIONS_PATH", over.versions),
        ("RML_ASSETS_PATH", over.assets),
        ("RML_LIBS_PATH", over.libs),
        ("RML_AUTH_PATH", over.auth),
        ("RML_RUNTIME_PATH", over.runtime),
        ("RML_INSTANCES_PATH", over.instances),
        ("RML_SERVERS_PATH", over.servers),
    ]
    .into_iter()
    .filter_map(|(name, path)| Some((name, path?)))
    .collect()
}

/// Errors can hold what Modrinth said.
pub fn print_error(error: impl std::fmt::Display) {
    let text = error.to_string();
    let lines: Vec<String> = text.lines().map(text::sanitize).collect();
    eprintln!("error: {}", lines.join("\n"));
}

pub fn fail(error: impl std::fmt::Display) -> ! {
    print_error(error);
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
