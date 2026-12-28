use clap::Parser;

pub(crate) mod commands;
pub mod completion;
#[cfg(any(feature = "instances", feature = "resman-screenshots"))]
pub(crate) mod date;
mod handler;
#[cfg(feature = "curseforge")]
pub(crate) mod html;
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

/// Errors can hold what a file or the network said.
pub fn print_error(error: impl std::fmt::Display) {
    eprintln!("error: {}", text::sanitize_lines(&error.to_string()));
}

pub fn fail(error: impl std::fmt::Display) -> ! {
    print_error(error);
    std::process::exit(1)
}

pub fn warn_not_encrypted(file: &std::path::Path) {
    if !matches!(rmlib::core::secret::is_encrypted(file), Ok(false)) {
        return;
    }
    let advice = if cfg!(target_os = "linux") {
        "; a password store such as GNOME Keyring or KWallet protects it"
    } else {
        ""
    };
    eprintln!(
        "{}: {} is not encrypted: anyone who copies it can use the login{advice}",
        musutils::types::Status::Warn.for_stderr(),
        text::sanitize(&file.display().to_string())
    );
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
    #[cfg(feature = "profiles")]
    {
        let parse = |args: &[&str]| Cli::try_parse_from([&["rml", "login", "ely"], args].concat());
        assert!(parse(&["--renew", "Alex", "--json"]).is_ok());
        assert!(parse(&["--browser", "--save", "--no-site"]).is_ok());
        assert!(parse(&["--no-site", "--patch"]).is_err());
        for other in ["--browser", "--save", "--patch", "--ask", "--login=a"] {
            assert!(parse(&["--renew", "Alex", other]).is_err(), "{other}");
        }
    }
}
