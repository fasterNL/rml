use clap::Args;
use musutils::types::Status;

use rmlib::extra::modrinth::version;

use crate::cli::text::sanitize;

#[derive(Args, Debug)]
pub struct VersionArgs {
    #[arg(help = "Version ID")]
    pub version_id: String,
}

pub async fn handler(args: VersionArgs, json: bool) {
    let v = match version::get_version(&args.version_id).await {
        Ok(v) => v,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    if json {
        match serde_json::to_string_pretty(&v) {
            Ok(s) => println!("{s}"),
            Err(e) => crate::cli::fail(e),
        }
        return;
    }

    let line = musutils::types::line::draw_auto_colored('=', 35, musutils::color::Colors::Yellow);

    println!("{line}");
    println!(
        "{} {} ({})",
        Status::Ok.as_auto_colored_str(),
        sanitize(&v.name),
        sanitize(&v.version_number)
    );
    println!("{line}");
    println!(
        "{} id:        {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&v.id)
    );
    println!(
        "{} project:   {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&v.project_id)
    );
    println!(
        "{} type:      {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&v.version_type)
    );
    println!(
        "{} published: {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&v.date_published)
    );
    println!(
        "{} mc:        {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&v.game_versions.join(", "))
    );
    println!(
        "{} loaders:   {}",
        Status::Note.as_auto_colored_str(),
        sanitize(&v.loaders.join(", "))
    );
    if let Some(f) = v.primary_file() {
        println!(
            "{} file:      {} ({} bytes)",
            Status::Note.as_auto_colored_str(),
            sanitize(&f.filename),
            f.size
        );
    }
    if !v.dependencies.is_empty() {
        println!(
            "{} deps:      {}",
            Status::Note.as_auto_colored_str(),
            v.dependencies.len()
        );
    }
    println!("{line}");
}
