use clap::Args;
use musutils::types::Status;

#[derive(Args, Debug)]
pub struct LogoutArgs {
    #[arg(short = 'j', long = "json", help = "Print the result as JSON")]
    pub json: bool,
}

pub fn handler(args: LogoutArgs, auth_path: Option<std::path::PathBuf>) {
    if let Err(e) = rmlib::core::auth::clear_tokens_at(auth_path.as_deref()) {
        crate::cli::fail(format_args!(
            "failed to remove saved Microsoft tokens: {}",
            e
        ));
    }

    #[cfg(feature = "profiles")]
    if rmlib::extra::profiles::list_profiles_at(
        auth_path.as_deref(),
        rmlib::extra::profiles::ProfileKind::Ms,
    )
    .is_ok_and(|p| !p.is_empty())
    {
        eprintln!(
            "Saved Microsoft profiles remain on disk. Use rml profiles delete NAME to remove them."
        );
    }
    if args.json {
        println!("{{\"ok\": true}}");
        return;
    }

    println!(
        "{}: Microsoft tokens removed",
        Status::Ok.as_auto_colored_str()
    );
}
