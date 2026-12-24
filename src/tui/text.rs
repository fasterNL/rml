//! Making text that came from files or the network safe to draw.

use ratatui::style::{Color, Modifier, Style};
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
    pub fn clean(&mut self, lines: &[String]) -> Vec<Output> {
        let mut text = std::mem::take(&mut self.last);
        for line in lines {
            text.push('\n');
            text.push_str(&sanitize(line));
        }
        self.last = text.rsplit('\n').next().unwrap_or("").to_string();
        let out = mask(&text);
        let texts = out.split('\n').skip(1);
        texts
            .zip(lines)
            .map(|(text, raw)| Output::new(text, raw))
            .collect()
    }
}

/// A line a command printed, safe to draw, with the colours it had.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Output {
    pub text: String,
    /// Where in the text a style starts; none if the line has no colours.
    pub styles: Vec<(usize, Style)>,
}

#[cfg(test)]
impl<T: Into<String>> From<T> for Output {
    fn from(text: T) -> Self {
        Self {
            text: text.into(),
            styles: Vec::new(),
        }
    }
}

impl Output {
    fn new(text: &str, raw: &str) -> Self {
        let (plain, mut styles) = colours(raw);
        // Something was hidden in it: the places are not the same any more
        if plain != text || styles.iter().all(|s| s.1 == Style::new()) {
            styles.clear();
        }
        Self {
            text: text.to_string(),
            styles,
        }
    }
}

/// The text of a line and its styles. Only colours and emphasis are understood;
/// everything else a terminal would do is dropped by [`sanitize`].
fn colours(raw: &str) -> (String, Vec<(usize, Style)>) {
    let mut text = String::new();
    let mut styles = vec![(0, Style::new())];
    let mut style = Style::new();
    let mut rest = raw;
    let mut from = 0;
    while let Some(start) = rest[from..].find("\u{1b}[").map(|at| at + from) {
        let codes = &rest[start + 2..];
        let end = codes.find(|c: char| !c.is_ascii_digit() && c != ';' && c != ':');
        match end.filter(|&end| codes[end..].starts_with('m')) {
            Some(end) => {
                text.push_str(&sanitize(&rest[..start]));
                style = select(style, &codes[..end]);
                // Several codes in a row make one style
                styles.retain(|s| s.0 < text.len());
                styles.push((text.len(), style));
                rest = &codes[end + 1..];
                from = 0;
            }
            None => from = start + 2,
        }
    }
    text.push_str(&sanitize(rest));
    (text, styles)
}

/// `style` after the "select graphic rendition" with these codes.
fn select(mut style: Style, codes: &str) -> Style {
    let mut codes = codes
        .split([';', ':'])
        .map(|code| code.parse::<u8>().unwrap_or(0));
    while let Some(code) = codes.next() {
        style = match code {
            0 => Style::new(),
            1 => style.add_modifier(Modifier::BOLD),
            2 => style.add_modifier(Modifier::DIM),
            3 => style.add_modifier(Modifier::ITALIC),
            4 => style.add_modifier(Modifier::UNDERLINED),
            7 => style.add_modifier(Modifier::REVERSED),
            22 => style.remove_modifier(Modifier::BOLD | Modifier::DIM),
            23 => style.remove_modifier(Modifier::ITALIC),
            24 => style.remove_modifier(Modifier::UNDERLINED),
            27 => style.remove_modifier(Modifier::REVERSED),
            30..=37 => style.fg(Color::Indexed(code - 30)),
            90..=97 => style.fg(Color::Indexed(code - 90 + 8)),
            40..=47 => style.bg(Color::Indexed(code - 40)),
            100..=107 => style.bg(Color::Indexed(code - 100 + 8)),
            39 => Style { fg: None, ..style },
            49 => Style { bg: None, ..style },
            38 | 48 => {
                let mut next = || codes.next().unwrap_or(0);
                let color = match next() {
                    5 => Color::Indexed(next()),
                    2 => Color::Rgb(next(), next(), next()),
                    _ => return style,
                };
                if code == 38 {
                    style.fg(color)
                } else {
                    style.bg(color)
                }
            }
            _ => style,
        };
    }
    style
}
