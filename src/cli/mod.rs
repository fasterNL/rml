use clap::Parser;

pub(crate) mod commands;
pub mod completion;
mod handler;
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
