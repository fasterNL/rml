//! Making text that came from files or the network safe to draw.

use rmlib::extra::instances::crash::mask;

/// One line without escape sequences, control or text direction characters;
/// tabs become spaces.
pub fn sanitize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut column = 0;
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => skip_csi(&mut chars),
                Some(']' | 'P' | 'X' | '^' | '_') => skip_string(&mut chars),
                Some(' '..='/') => {
                    while chars.next_if(|c| matches!(c, ' '..='/')).is_some() {}
                    chars.next();
                }
                _ => {}
            },
            '\u{9b}' => skip_csi(&mut chars),
            '\u{90}' | '\u{98}' | '\u{9d}'..='\u{9f}' => skip_string(&mut chars),
            '\t' => {
                let spaces = 4 - column % 4;
                out.extend(std::iter::repeat_n(' ', spaces));
                column += spaces;
            }
            c if c.is_control() => {}
            '\u{200e}'
            | '\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}' => {}
            c => {
                out.push(c);
                column += 1;
            }
        }
    }
    out
}

fn skip_csi(chars: &mut impl Iterator<Item = char>) {
    for c in chars {
        if matches!(c, '@'..='~') {
            break;
        }
    }
}

/// OSC and the other sequences that carry a string, ended by BEL or ST.
fn skip_string(chars: &mut impl Iterator<Item = char>) {
    let mut escaped = false;
    for c in chars {
        if c == '\u{7}' || c == '\u{9c}' || (escaped && c == '\\') {
            break;
        }
        escaped = c == '\u{1b}';
    }
}

/// [`sanitize`] with tokens and user names hidden.
pub fn clean(text: &str) -> String {
    mask(&sanitize(text))
}

/// [`clean`] for text of several lines.
pub fn clean_lines(text: &str) -> Vec<String> {
    let safe: Vec<String> = text.lines().map(sanitize).collect();
    // Masked as one text: a secret may be on the line after its name
    mask(&safe.join("\n"))
        .split('\n')
        .map(str::to_string)
        .collect()
}

/// [`clean_lines`] for text that comes in pieces.
#[derive(Default)]
pub struct Cleaner {
    /// The line before: a secret may follow its name after it.
    last: String,
}

impl Cleaner {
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
