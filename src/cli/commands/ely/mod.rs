mod session;
mod skins;

use std::path::PathBuf;

use clap::{Args, Subcommand};
use rmlib::extra::ely::skins::{ElySession, ElySkins};
use serde::Serialize;

use crate::cli::fail;
use crate::cli::text::sanitize;

#[cfg(feature = "tui")]
pub use skins::filter_of;

#[derive(Args)]
pub struct ElyArgs {
    #[arg(short = 'j', long, global = true, help = "Print results as JSON")]
    json: bool,
    #[arg(
        long,
        global = true,
        value_name = "KEY",
        help = "Account key (`identity` cookie) for this command only; visible in shell history and process list, prefer ELY_COOKIE"
    )]
    cookie: Option<String>,
    #[arg(
        long,
        global = true,
        value_name = "NAME",
        conflicts_with = "cookie",
        help = "Use this saved account of the site instead of the current one"
    )]
    site_account: Option<String>,
    #[arg(
        long,
        global = true,
        value_name = "DIR",
        help = "Directory holding the saved session (default: auth_path from config)"
    )]
    auth_path: Option<PathBuf>,
    #[command(subcommand)]
    command: ElyCommands,
}

#[derive(Subcommand)]
enum ElyCommands {
    /// Manage the Ely.by website session
    Session {
        #[command(subcommand)]
        command: session::SessionCommands,
    },
    /// Show the account of the current session
    Whoami,
    /// Browse and manage skins
    Skins {
        #[command(subcommand)]
        command: skins::SkinsCommands,
    },
}

/// Options shared by every `rml ely` command.
struct Context {
    json: bool,
    cookie: Option<String>,
    site_account: Option<String>,
    auth_path: Option<PathBuf>,
}

impl Context {
    /// Client for the account: `--cookie` or `--site-account`, then `ELY_COOKIE`, then the
    /// current saved session.
    fn account(&self) -> ElySkins {
        let dir = self.auth_path.as_deref();
        match self.cookie.as_deref() {
            Some(key) => ElySession::parse(key),
            None => match &self.site_account {
                Some(name) => rmlib::extra::ely::skins::site_session_at(dir, name),
                None => rmlib::extra::ely::skins::resolve_session(None, dir),
            },
        }
        .map(ElySkins::new)
        .unwrap_or_else(|e| fail(format_args!("{e} (see `rml ely session --help`)")))
    }

    /// Print `value` as JSON, or run `text` for a readable form.
    fn print<T: Serialize>(&self, value: &T, text: impl FnOnce(&T)) {
        if !self.json {
            return text(value);
        }
        match serde_json::to_string_pretty(value) {
            Ok(json) => println!("{json}"),
            Err(e) => fail(e),
        }
    }
}

/// Names and descriptions are written by strangers: keep them from controlling the terminal.
fn clean(text: &str) -> String {
    sanitize(&text.replace(char::is_control, " "))
}

pub async fn handle(args: ElyArgs) {
    let context = Context {
        json: args.json,
        cookie: args.cookie,
        site_account: args.site_account,
        auth_path: args.auth_path.map(musutils::fs::expand),
    };
    if context.site_account.is_some() && matches!(args.command, ElyCommands::Session { .. }) {
        fail("--site-account is for the commands that use an account");
    }
    match args.command {
        ElyCommands::Session { command } => session::handle(command, &context).await,
        ElyCommands::Whoami => {
            let account = context.account().whoami().await.unwrap_or_else(|e| fail(e));
            context.print(&account, session::print_account);
        }
        ElyCommands::Skins { command } => skins::handle(command, &context).await,
    }
}
