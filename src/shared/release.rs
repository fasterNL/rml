//! Whether a newer release is published. Nothing is downloaded, and nothing
//! about the user is sent.

use serde_json::Value;

use super::{Outcome, error};

const LATEST: &str = "https://api.github.com/repos/musdev13/rml/releases/latest";
const PAGES: &str = "https://github.com/musdev13/rml/";

/// The version of this build.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// The latest release, compared with this build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// The version of `rml` of the latest release.
    pub latest: String,
    /// The page of that release.
    pub url: String,
    /// Whether it is newer than [`CURRENT`].
    pub newer: bool,
}

/// Asks GitHub for the latest release.
pub async fn check() -> Outcome<Check> {
    let text = musutils::http::get_github_json_str(LATEST)
        .await
        .map_err(|e| format!("cannot ask GitHub for the latest release: {}", error(e)))?;
    read(&text, CURRENT)
}

/// The numbers of `1.2.3`.
fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

/// Reads the answer: a tag such as `v0.18.1-0.18.0-0.9.0` begins with the
/// version of `rml`.
fn read(text: &str, current: &str) -> Outcome<Check> {
    let odd = || "GitHub answered with no release that can be read".to_string();
    let json: Value = serde_json::from_str(text).map_err(|_| odd())?;
    let tag = json["tag_name"].as_str().ok_or_else(odd)?;
    let tag = tag.strip_prefix('v').unwrap_or(tag);
    let latest = tag.split('-').next().unwrap_or_default();
    let found = numbers(latest).ok_or_else(odd)?;
    let url = json["html_url"].as_str().ok_or_else(odd)?;
    // Shown to be opened: only a page of this project, in plain characters
    if !url.starts_with(PAGES) || !url.chars().all(|c| c.is_ascii_graphic()) || url.contains("..") {
        return Err("the release names a page outside of the project".into());
    }
    // A build before its release has the number only, as `1.2.3-dev` has
    let own = current.split(['-', '+']).next().and_then(numbers);
    let newer = own.is_some_and(|own| {
        let length = own.len().max(found.len());
        let padded = |v: &[u64]| {
            let mut v = v.to_vec();
            v.resize(length, 0);
            v
        };
        padded(&found) > padded(&own)
    });
    Ok(Check {
        latest: latest.to_string(),
        url: url.to_string(),
        newer,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, url: &str) -> String {
        serde_json::json!({"tag_name": tag, "html_url": url}).to_string()
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        let url = "https://github.com/musdev13/rml/releases/tag/x";
        let newer = |tag: &str, own: &str| read(&answer(tag, url), own).unwrap().newer;
        assert!(newer("v0.18.1-0.18.0-0.9.0", "0.18.0"));
        assert!(newer("v0.100.0-0.1.0-0.1.0", "0.99.0"));
        assert!(newer("v1.0", "0.99.9"));
        assert!(!newer("v0.18.1-0.18.0-0.9.0", "0.18.1"));
        assert!(!newer("v0.9.0", "0.18.1"));
        assert!(!newer("v0.18", "0.18.0"));
        assert_eq!(
            read(&answer("v0.19.0-0.19.0-0.9.0", url), "0.18.0")
                .unwrap()
                .latest,
            "0.19.0"
        );
    }

    #[test]
    fn only_a_page_of_the_project_is_taken() {
        for url in [
            "https://example.com/musdev13/rml/",
            "https://github.com/musdev13/rml-other/releases",
            "https://github.com/musdev13/rml/../../other",
            "https://github.com/musdev13/rml/releases\u{1b}[2J",
        ] {
            assert!(read(&answer("v9.0.0", url), "0.1.0").is_err(), "{url}");
        }
        assert!(read(&answer("nightly", PAGES), "0.1.0").is_err());
        assert!(read("{}", "0.1.0").is_err());
    }
}
