//! Making text from files, servers or the network safe to print.

/// One line without escape sequences, control or text direction characters;
/// tabs become spaces.
pub fn sanitize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut column = 0;
    let mut endless = false;
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => skip_csi(&mut chars),
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    skip_string(&mut chars);
                }
                Some(' '..='/') => {
                    while chars.next_if(|c| matches!(c, ' '..='/')).is_some() {}
                    chars.next();
                }
                _ => {}
            },
            '\u{9b}' => skip_csi(&mut chars),
            // Also a letter in a wrong encoding: then no end follows, and the text stays
            '\u{90}' | '\u{98}' | '\u{9d}'..='\u{9f}' if !endless => {
                let mut rest = chars.clone();
                if skip_string(&mut rest) {
                    chars = rest;
                } else {
                    endless = true;
                }
            }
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

/// [`sanitize`] for text of several lines.
pub fn sanitize_lines(text: &str) -> String {
    let lines: Vec<String> = text.lines().map(sanitize).collect();
    lines.join("\n")
}

/// [`sanitize`] for errors, paths and other things that print themselves.
pub fn printable(value: impl std::fmt::Display) -> String {
    sanitize(&value.to_string())
}

fn skip_csi(chars: &mut impl Iterator<Item = char>) {
    for c in chars {
        if matches!(c, '@'..='~') {
            break;
        }
    }
}

/// OSC and the other sequences that carry a string, ended by BEL or ST.
/// `false` if the end is missing.
fn skip_string(chars: &mut impl Iterator<Item = char>) -> bool {
    let mut escaped = false;
    for c in chars {
        if c == '\u{7}' || c == '\u{9c}' || (escaped && c == '\\') {
            return true;
        }
        escaped = c == '\u{1b}';
    }
    false
}
