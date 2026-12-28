use clap::Args;

use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

use musutils::types::Status;
#[cfg(feature = "profiles")]
use rmlib::extra::profiles::{Profile, ProfileKind, save_profile_at};

use crate::cli::text::sanitize;

/// `--renew` is there only with profiles.
const RENEW: &str = if cfg!(feature = "profiles") {
    "renew"
} else {
    "browser"
};

#[derive(Args, Debug)]
pub struct ElyArgs {
    #[arg(short = 'a', long = "ask", conflicts_with_all = ["login", "passwd", "browser"], help = "Prompt interactively for the username and password")]
    pub ask: bool,

    #[arg(
        short = 'l',
        long = "login",
        required_unless_present_any = ["ask", "patch", "browser", RENEW], help = "Ely.by username or email address")]
    pub login: Option<String>,

    #[arg(
        short = 'p',
        long = "passwd",
        required_unless_present_any = ["ask", "patch", "passwd_stdin", "browser", RENEW], help = "Ely.by account password")]
    pub passwd: Option<String>,

    #[arg(long, conflicts_with_all=["ask","passwd"],requires="login",help="Read one password line from stdin")]
    pub passwd_stdin: bool,
    #[arg(long, conflicts_with_all = ["ask", "login", "passwd", "passwd_stdin", "patch"], help = "Sign in through Ely.by in a web browser")]
    pub browser: bool,

    #[cfg(feature = "profiles")]
    #[arg(
        long,
        requires = "browser",
        // clap drops `requires` when `browser` conflicts with what is given
        conflicts_with_all = ["ask", "login", "passwd", "passwd_stdin", "patch"],
        help = "With --browser --save, do not connect the account on the Ely.by site"
    )]
    pub no_site: bool,

    #[cfg(feature = "profiles")]
    #[arg(
        long,
        value_name = "NAME",
        conflicts_with_all = ["ask", "login", "passwd", "passwd_stdin", "browser", "patch", "save", "no_wait"],
        help = "Renew only this saved profile, if it is about to expire; prints no tokens",
        add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::profile_names)
    )]
    pub renew: Option<String>,

    #[arg(long, help = "Print sensitive data without prompting")]
    pub no_wait: bool,
    #[arg(long = "patch",conflicts_with_all=["ask","login","passwd","passwd_stdin"], help = "Install the Ely.by authlib patch")]
    pub patch: bool,

    #[arg(
        long,
        value_name = "LIBS_PATH",
        requires = "patch",
        help = "Path to the libraries directory"
    )]
    pub libs: Option<PathBuf>,

    #[arg(short = 'j', long = "json", conflicts_with_all = ["ask"], help = "Print results as JSON")]
    pub json: bool,

    #[cfg(feature = "profiles")]
    #[arg(long, help = "Save the account as a profile")]
    pub save: bool,

    #[cfg(feature = "profiles")]
    #[arg(
        long = "auth-path",
        value_name = "DIR",
        help = "Directory holding saved profiles (default: auth_path from config)"
    )]
    pub auth_path: Option<PathBuf>,
}

fn prompt_login() -> io::Result<String> {
    print!("login: ");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().to_string())
}

fn prompt_passwd() -> io::Result<String> {
    rpassword::prompt_password("passwd: ")
}

pub async fn handler(mut args: ElyArgs) {
    #[cfg(feature = "profiles")]
    if let Some(name) = &args.renew {
        let dir = args.auth_path.as_deref();
        return super::renew::renew(ProfileKind::Ely, name, dir, args.json).await;
    }
    if args.passwd_stdin {
        let mut password = String::new();
        if io::stdin()
            .read_line(&mut password)
            .unwrap_or_else(|e| crate::cli::fail(e))
            == 0
        {
            crate::cli::fail("missing password")
        }
        args.passwd = Some(password.trim_end_matches(['\n', '\r']).to_string());
    }
    let (login, passwd) = if args.ask {
        let login = match prompt_login() {
            Ok(l) => l,
            Err(e) => {
                crate::cli::fail(format_args!("failed to read login: {}", e));
            }
        };
        let passwd = match prompt_passwd() {
            Ok(p) => p,
            Err(e) => {
                crate::cli::fail(format_args!("failed to read password: {}", e));
            }
        };
        (login, passwd)
    } else if let (Some(login), Some(passwd)) = (args.login, args.passwd) {
        (login, passwd)
    } else {
        (String::new(), String::new())
    };

    if args.patch
        && let Err(e) = rmlib::extra::ely::install_patch(args.libs, args.json).await
    {
        crate::cli::fail(format_args!("failed to install authlib patch: {}", e));
    }

    if login.is_empty() && !args.browser {
        if args.patch && args.json {
            println!("{}", serde_json::json!({"ok":true}));
        }
        return;
    }

    let res = if args.browser {
        rmlib::extra::ely::login_with_browser(|device| {
            eprintln!(
                "{}: open {} and choose your Ely.by account",
                Status::Task.as_auto_colored_str(),
                sanitize(&device.verification_uri)
            );
            eprintln!(
                "{}: authorization code: {} (expires in {} seconds)",
                Status::Inf.as_auto_colored_str(),
                sanitize(&device.user_code),
                device.expires_in
            );
            if io::stdin().is_terminal() && io::stderr().is_terminal() {
                eprint!(
                    "{}: press Enter to open the Ely.by page...",
                    Status::Inf.as_auto_colored_str()
                );
                let _ = io::stderr().flush();
                let mut input = String::new();
                if io::stdin().read_line(&mut input).is_err() {
                    eprintln!();
                    eprintln!(
                        "{}: could not read Enter; open the URL above manually",
                        Status::Warn.as_auto_colored_str()
                    );
                    return;
                }
                eprintln!();
            }
            if !open_browser(&device.verification_uri) {
                eprintln!(
                    "{}: open the URL above in your browser",
                    Status::Warn.as_auto_colored_str()
                );
            }
        })
        .await
        .unwrap_or_else(|e| {
            crate::cli::fail(format_args!("Ely.by browser authentication failed: {e}"))
        })
    } else {
        match rmlib::extra::ely::login(login.clone(), passwd.clone()).await {
            Ok(r) => r,
            Err(e)
                if e.downcast_ref::<rmlib::extra::ely::ElyAuthError>()
                    .is_some_and(|e| {
                        matches!(e, rmlib::extra::ely::ElyAuthError::TwoFactorRequired)
                    }) =>
            {
                let code =
                    rpassword::prompt_password("Ely.by two-factor code: ").unwrap_or_else(|e| {
                        crate::cli::fail(format_args!("failed to read two-factor code: {e}"))
                    });
                rmlib::extra::ely::login_with_totp(login, passwd, Some(&code))
                    .await
                    .unwrap_or_else(|e| {
                        crate::cli::fail(format_args!("Ely.by authentication failed: {e}"))
                    })
            }
            Err(e) => crate::cli::fail(format_args!("Ely.by authentication failed: {e}")),
        }
    };

    #[cfg(feature = "profiles")]
    if args.save {
        let profile = Profile::from_ely(rmlib::extra::ely::AuthResult {
            access_token: res.access_token.clone(),
            client_token: res.client_token.clone(),
            profile_id: res.profile_id.clone(),
            profile_name: res.profile_name.clone(),
            refresh_token: res.refresh_token.clone(),
            expires_in: res.expires_in,
        });
        match save_profile_at(args.auth_path.as_deref(), ProfileKind::Ely, &profile) {
            Ok(path) => {
                eprintln!(
                    "{}: profile saved to {}",
                    Status::Ok.as_auto_colored_str(),
                    sanitize(&path.display().to_string())
                );
                crate::cli::warn_not_encrypted(&path);
            }
            Err(e) => crate::cli::fail(format_args!("failed to save profile: {}", e)),
        }
        // Only where a person can sign in to the site
        if args.browser && !args.no_site && io::stdin().is_terminal() && io::stderr().is_terminal()
        {
            connect_site(args.auth_path.as_deref(), &profile.username).await;
        }
    }

    // The refresh token is for the saved profile only, never for output
    let res = rmlib::extra::ely::AuthResult {
        refresh_token: None,
        ..res
    };

    if args.json {
        match serde_json::to_string_pretty(&res) {
            Ok(pretty) => println!("{pretty}"),
            Err(e) => crate::cli::fail(format_args!("failed to serialize auth result: {}", e)),
        }
        return;
    }

    if !super::ms::confirm::confirm("Press Enter to show authentication data...", args.no_wait) {
        return;
    }
    let line = musutils::types::line::draw_auto_colored('=', 35, musutils::color::Colors::Yellow);

    println!("{line}");
    println!(
        "{} Ely.by authentication successful",
        Status::Ok.as_auto_colored_str()
    );
    println!("{line}");

    println!(
        "{} Access token: {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&res.access_token)
    );
    println!(
        "{} Client token: {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&res.client_token)
    );
    println!(
        "{} Profile ID: {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&res.profile_id)
    );
    println!(
        "{} Profile name: {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&res.profile_name)
    );

    println!("{line}");
}

/// Saves the login of the site for this account. A failure is only a warning.
#[cfg(feature = "profiles")]
async fn connect_site(dir: Option<&std::path::Path>, name: &str) {
    eprintln!(
        "{}: connecting the Ely.by site; the browser opens once more (up to 60 seconds)",
        Status::Task.for_stderr()
    );
    let open = |url: &str| {
        if !open_browser(url) {
            eprintln!(
                "{}: open {} in your browser",
                Status::Warn.for_stderr(),
                sanitize(url)
            );
        }
    };
    match rmlib::extra::ely::skins::connect_site_at(dir, name, open).await {
        Ok(_) => eprintln!("{}: Ely.by site connected", Status::Ok.for_stderr()),
        Err(e) => eprintln!(
            "{}: the Ely.by site was not connected: {}; try `rml ely session import`",
            Status::Warn.for_stderr(),
            sanitize(&e.to_string())
        ),
    }
}

fn open_browser(url: &str) -> bool {
    // What the opener prints must not mix into JSON on stdout
    crate::cli::opener::command(url)
        .stdout(std::process::Stdio::null())
        .spawn()
        .is_ok()
}
