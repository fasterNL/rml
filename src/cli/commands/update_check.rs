use musutils::types::Status;

use crate::shared::release;

pub async fn handle(json: bool) {
    let found = release::check()
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));
    if json {
        println!(
            "{}",
            serde_json::json!({
                "current": release::CURRENT,
                "latest": found.latest,
                "newer": found.newer,
                "url": found.url,
            })
        );
    } else if found.newer {
        println!(
            "{}: rml {} is out (this is {}): {}",
            Status::Inf.as_colored_str(),
            found.latest,
            release::CURRENT,
            found.url
        );
    } else {
        println!(
            "{}: rml {} is up to date",
            Status::Ok.as_colored_str(),
            release::CURRENT
        );
    }
}
