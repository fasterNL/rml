//! Making text that came from files or the network safe to show.

#[cfg(feature = "instances")]
use rmlib::extra::instances::crash::mask;

pub use crate::cli::text::sanitize;

/// [`sanitize`] with tokens and user names hidden.
pub fn clean(text: &str) -> String {
    #[cfg(feature = "instances")]
    return mask(&sanitize(text));
    // A build without instances keeps no tokens to hide
    #[cfg(not(feature = "instances"))]
    sanitize(text)
}

#[cfg(any(feature = "tui", feature = "gui"))]
/// [`clean`] for text of several lines.
pub fn clean_lines(text: &str) -> Vec<String> {
    let safe: Vec<String> = text.lines().map(sanitize).collect();
    // Masked as one text: a secret may be on the line after its name
    mask(&safe.join("\n"))
        .split('\n')
        .map(str::to_string)
        .collect()
}

#[cfg(any(feature = "tui", feature = "gui"))]
/// [`clean_lines`] for text that comes in pieces.
#[derive(Default)]
pub struct Masker {
    /// The line before: a secret may follow its name after it.
    last: String,
}

#[cfg(any(feature = "tui", feature = "gui"))]
impl Masker {
    /// As many lines as it was given.
    pub fn clean(&mut self, lines: &[String]) -> Vec<String> {
        let mut text = std::mem::take(&mut self.last);
        for line in lines {
            text.push('\n');
            text.push_str(&sanitize(line));
        }
        self.last = text.rsplit('\n').next().unwrap_or("").to_string();
        let out = mask(&text);
        out.split('\n').skip(1).map(str::to_string).collect()
    }
}
