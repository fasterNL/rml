use clap::Args;

use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

use musutils::types::Status;

#[derive(Args, Debug)]
pub struct ElyArgs {
    #[arg(short = 'a', long = "ask", conflicts_with_all = ["login", "passwd", "browser"], help = "Prompt interactively for the username and password")]
    pub ask: bool,

    #[arg(
        short = 'l',
        long = "login",
        required_unless_present_any = ["ask", "patch", "browser"], help = "Ely.by username or email address")]
    pub login: Option<String>,

    #[arg(
        short = 'p',
        long = "passwd",
        required_unless_present_any = ["ask", "patch", "passwd_stdin", "browser"], help = "Ely.by account password")]
    pub passwd: Option<String>,

    #[arg(long, conflicts_with_all=["ask","passwd"],requires="login",help="Read one password line from stdin")]
    pub passwd_stdin: bool,
    #[arg(long, conflicts_with_all = ["ask", "login", "passwd", "passwd_stdin", "patch"], help = "Sign in through Ely.by in a web browser")]
    pub browser: bool,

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
                device.verification_uri
            );
            eprintln!(
                "{}: authorization code: {} (expires in {} seconds)",
                Status::Inf.as_auto_colored_str(),
                device.user_code,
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
        use rmlib::extra::profiles::{Profile, ProfileKind, save_profile_at};
        let profile = Profile {
            username: res.profile_name.clone(),
            uuid: Some(res.profile_id.clone()),
            access_token: res.access_token.clone(),
            client_token: Some(res.client_token.clone()),
            xuid: None,
            has_license: None,
            refresh_token: None,
            expires_at: None,
        };
        match save_profile_at(args.auth_path.as_deref(), ProfileKind::Ely, &profile) {
            Ok(path) => eprintln!(
                "{}: profile saved to {}",
                Status::Ok.as_auto_colored_str(),
                path.display()
            ),
            Err(e) => crate::cli::fail(format_args!("failed to save profile: {}", e)),
        }
    }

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
        res.access_token
    );
    println!(
        "{} Client token: {}",
        Status::Note.as_auto_colored_str(),
        res.client_token
    );
    println!(
        "{} Profile ID: {}",
        Status::Note.as_auto_colored_str(),
        res.profile_id
    );
    println!(
        "{} Profile name: {}",
        Status::Note.as_auto_colored_str(),
        res.profile_name
    );

    println!("{line}");
}

fn open_browser(url: &str) -> bool {
    #[cfg(target_os = "linux")]
    let result = std::process::Command::new("xdg-open").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    result.is_ok()
}
