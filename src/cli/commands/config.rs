use crate::cli::fail;
use clap::Subcommand;
use musutils::types::Status;
use rmlib::core::config::Paths;

#[derive(Subcommand)]
pub enum ConfigCommand {
    /// Print the location of paths.json
    Path,
    /// Show effective directories
    Show,
}
pub fn handle(command: ConfigCommand) {
    match command {
        ConfigCommand::Path => println!(
            "{}",
            musutils::fs::config::config_path("rml", "paths.json").display()
        ),
        ConfigCommand::Show => {
            let p = Paths::load().unwrap_or_else(|e| fail(e));
            println!(
                "{}",
                serde_json::json!({"versions":p.versions_pathbuf(),"assets":p.assets_pathbuf(),"libs":p.libs_pathbuf(),"auth":p.auth_pathbuf()})
            )
        }
    }
}
pub async fn doctor(network: bool) {
    println!("  /\\_/\\");
    println!(" ( o.o )");
    println!("  > ^ <");
    println!("  meow~");
    let p = Paths::load().unwrap_or_else(|e| fail(e));
    let mut ok = true;
    for path in [
        p.versions_pathbuf(),
        p.assets_pathbuf(),
        p.libs_pathbuf(),
        p.auth_pathbuf(),
    ] {
        let writable = path
            .ancestors()
            .find(|dir| dir.exists())
            .is_some_and(|dir| dir.is_dir() && tempfile::tempfile_in(dir).is_ok());
        println!(
            "{}  {}",
            if writable {
                Status::Ok.as_colored_str()
            } else {
                Status::Warn.as_colored_str()
            },
            path.display()
        );
        ok &= writable;
    }
    match std::process::Command::new("java").arg("-version").output() {
        Ok(out) if out.status.success() => {
            println!(
                "{}: {}",
                Status::Ok.as_colored_str(),
                String::from_utf8_lossy(&out.stderr).trim()
            )
        }
        _ => {
            ok = false;
            eprintln!(
                "{}: Java unavailable on PATH",
                Status::Warn.as_colored_str()
            );
        }
    }
    if network {
        match rmlib::core::version::fetch_list().await {
            Ok(_) => println!(
                "{}: Minecraft manifest reachable",
                Status::Ok.as_colored_str()
            ),
            Err(e) => fail(e),
        }
    }
    if !ok {
        std::process::exit(1)
    }
}
