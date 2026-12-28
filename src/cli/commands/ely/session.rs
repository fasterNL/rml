use std::io;
use std::path::PathBuf;

use clap::{Subcommand, ValueEnum};
use musutils::types::Status;
use rmlib::extra::ely::skins::browser::{self, import_session};
use rmlib::extra::ely::skins::{
    ElyAccount, ElySession, ElySkins, add_site_at, delete_session_at, remember_site_id_at,
    site_accounts_at,
};
use serde_json::json;

use super::{Context, clean};
use crate::cli::fail;
use crate::cli::text::printable;

#[derive(Subcommand)]
pub enum SessionCommands {
    /// Import the session from a browser where you are signed in to ely.by
    Import {
        #[arg(long, value_enum, default_value = "auto", help = "Browser to read")]
        browser: Browser,
        #[arg(
            long,
            value_name = "DIR",
            help = "Browser profile directory; needs an explicit --browser"
        )]
        profile: Option<PathBuf>,
    },
    /// Save an account key (`identity` cookie of ely.by) entered by hand
    Set {
        #[arg(
            required_unless_present = "stdin",
            conflicts_with = "stdin",
            help = "Account key; visible in shell history and process list, prefer --stdin"
        )]
        key: Option<String>,
        #[arg(
            long,
            help = "Read the key from one line of stdin, hidden in a terminal"
        )]
        stdin: bool,
    },
    /// Forget the saved session; it stays valid on the site
    Logout,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Browser {
    Auto,
    Firefox,
    Floorp,
    Chrome,
    Chromium,
}

impl From<Browser> for browser::Browser {
    fn from(value: Browser) -> Self {
        match value {
            Browser::Auto => Self::Auto,
            Browser::Firefox => Self::Firefox,
            Browser::Floorp => Self::Floorp,
            Browser::Chrome => Self::Chrome,
            Browser::Chromium => Self::Chromium,
        }
    }
}

pub fn print_account(account: &ElyAccount) {
    println!("{} (id {})", clean(&account.nickname), account.id);
    match account.skin_id() {
        Some(id) => println!("skin: {id}"),
        None => println!("skin: none"),
    }
}

/// Save the session only after the site has accepted it.
async fn verify_and_save(session: &ElySession, context: &Context) -> ElyAccount {
    let account = ElySkins::new(session.clone())
        .whoami()
        .await
        .unwrap_or_else(|e| fail(e));
    let auth_path = context.auth_path.as_deref();
    let unreadable = site_accounts_at(auth_path).is_err();
    let path = add_site_at(auth_path, &account.nickname, session).unwrap_or_else(|e| fail(e));
    // Only spares asking for it later
    let _ = remember_site_id_at(auth_path, &account.nickname, account.id);
    eprintln!(
        "{}: session saved to {}",
        Status::Ok.as_auto_colored_str(),
        path.display()
    );
    if unreadable {
        eprintln!(
            "{}: the list of saved site accounts could not be read; it is kept under another \
             name beside the new one",
            Status::Warn.for_stderr()
        );
    }
    crate::cli::warn_not_encrypted(&path);
    account
}

fn read_key() -> io::Result<String> {
    use io::IsTerminal;
    if io::stdin().is_terminal() {
        return rpassword::prompt_password("key: ");
    }
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(line)
}

pub async fn handle(command: SessionCommands, context: &Context) {
    match command {
        SessionCommands::Import { browser, profile } => {
            let profile = profile.map(musutils::fs::expand);
            let imported = import_session(browser.into(), profile.as_deref())
                .await
                .unwrap_or_else(|e| fail(e));
            eprintln!(
                "{}: found a session in {}",
                Status::Inf.as_auto_colored_str(),
                printable(imported.profile.display())
            );
            let account = verify_and_save(&imported.session, context).await;
            context.print(&account, print_account);
        }
        SessionCommands::Set { key, .. } => {
            let key = key
                .map_or_else(read_key, Ok)
                .unwrap_or_else(|e| fail(format_args!("failed to read the key: {e}")));
            let session = ElySession::parse(&key).unwrap_or_else(|e| fail(e));
            let account = verify_and_save(&session, context).await;
            context.print(&account, print_account);
        }
        SessionCommands::Logout => {
            let removed =
                delete_session_at(context.auth_path.as_deref()).unwrap_or_else(|e| fail(e));
            context.print(&json!({"removed": removed}), |_| {
                println!(
                    "{}",
                    if removed {
                        "session removed"
                    } else {
                        "no saved session"
                    }
                );
            });
        }
    }
}
