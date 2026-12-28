//! Descriptions of CurseForge are web pages: their text for a terminal.

use super::text::sanitize;

const BLOCKS: &[&str] = &[
    "address",
    "article",
    "blockquote",
    "br",
    "dd",
    "details",
    "div",
    "dl",
    "dt",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "ol",
    "p",
    "pre",
    "section",
    "summary",
    "table",
    "tr",
    "ul",
];
const HIDDEN: &[&str] = &[
    "head", "iframe", "noscript", "script", "style", "svg", "template",
];

/// The lines of the page, headings with `## ` and list items with `- ` before them.
pub fn text(html: &str) -> Vec<String> {
    let mut page = Page::default();
    let mut rest = html;
    // Behind the last `>` no tag ends, and looking for one from every `<` takes long
    let plain = html.len() - html.rfind('>').map_or(0, |at| at + 1);
    while let Some(open) = rest.find('<') {
        page.add(&rest[..open]);
        let inside = &rest[open + 1..];
        if let Some(comment) = inside.strip_prefix("!--") {
            rest = comment.split_once("-->").map_or("", |(_, after)| after);
            continue;
        }
        let is_tag = inside.len() > plain
            && inside.starts_with(|c: char| c.is_ascii_alphabetic() || "/!?".contains(c));
        let Some((tag, after)) = is_tag.then(|| inside.split_once('>')).flatten() else {
            page.add("<");
            rest = inside;
            continue;
        };
        rest = after;
        let closes = tag.starts_with('/');
        let name = tag.trim_start_matches('/');
        let end = name.find(|c: char| !c.is_ascii_alphanumeric());
        let name = name[..end.unwrap_or(name.len())].to_ascii_lowercase();
        if HIDDEN.contains(&name.as_str()) && !closes && !tag.ends_with('/') {
            let closes = |at: &usize| {
                let end = rest[at + 2..].get(..name.len());
                end.is_some_and(|end| end.eq_ignore_ascii_case(&name))
            };
            let mut ends = rest.match_indices("</").map(|(at, _)| at);
            rest = ends.find(closes).map_or("", |at| &rest[at..]);
        } else if BLOCKS.contains(&name.as_str()) {
            page.end_line();
            page.prefix = match name.as_str() {
                _ if closes => "",
                "li" => "- ",
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "## ",
                // `<li><p>` is one line
                _ => page.prefix,
            };
            if name == "pre" {
                page.pre = !closes;
            }
        } else if matches!(name.as_str(), "td" | "th") && closes {
            page.add(" ");
        }
    }
    page.add(rest);
    page.end_line();
    while page.lines.last().is_some_and(String::is_empty) {
        page.lines.pop();
    }
    page.lines
}

#[derive(Default)]
struct Page {
    lines: Vec<String>,
    line: String,
    prefix: &'static str,
    pre: bool,
}

impl Page {
    fn add(&mut self, text: &str) {
        let text = decode(text);
        if self.pre {
            for (at, part) in text.split('\n').enumerate() {
                if at > 0 {
                    self.lines.push(sanitize(&std::mem::take(&mut self.line)));
                }
                self.line.push_str(part);
            }
            return;
        }
        for c in text.chars() {
            match c.is_whitespace() {
                true if self.line.is_empty() || self.line.ends_with(' ') => {}
                true => self.line.push(' '),
                false => self.line.push(c),
            }
        }
    }

    fn end_line(&mut self) {
        let line = sanitize(std::mem::take(&mut self.line).trim_end());
        if !line.is_empty() {
            let heading = self.prefix == "## ";
            if heading && !self.lines.is_empty() {
                self.lines.push(String::new());
            }
            self.lines.push(format!("{}{line}", self.prefix));
            self.prefix = "";
        }
    }
}

fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.char_indices().take(12).find(|(_, c)| *c == ';');
        let known = end.and_then(|(end, _)| Some((entity(&rest[1..end])?, end + 1)));
        let (text, length) = known.unwrap_or(('&', 1));
        out.push(text);
        rest = &rest[length..];
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "bull" => '•',
        "laquo" => '«',
        "raquo" => '»',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_becomes_its_text() {
        let page = "<h2>About</h2>\n<p>A &amp; <b>B</b><br>next&nbsp;line</p>\
            <ul><li>one</li>\n<li><p>two</p></li></ul><!-- no --><script>bad('<p>')</script>\
            <img src=x>after<table><tr><td>a</td><td>b</td></tr></table>";
        assert_eq!(
            text(page),
            [
                "## About",
                "A & B",
                "next line",
                "- one",
                "- two",
                "after",
                "a b"
            ]
        );
        assert_eq!(text("<p>x</p><h1>y</h1>"), ["x", "", "## y"]);
        assert_eq!(text("<pre>a\n  b</pre>"), ["a", "  b"]);
        assert_eq!(text("<pre>a<br>  b\nc</pre>d\ne"), ["a", "  b", "c", "d e"]);
    }

    #[test]
    fn broken_and_hostile_pages_are_harmless() {
        assert_eq!(text(""), [""; 0]);
        assert_eq!(text("1 < 2 && 3 > 2 <"), ["1 < 2 && 3 > 2 <"]);
        assert_eq!(text("<script>never closed"), [""; 0]);
        assert_eq!(text("a<!-- never closed"), ["a"]);
        assert_eq!(
            text("&#27;[31mred&#x202e;&#xffffffff;&bogus;"),
            ["red&#xffffffff;&bogus;"]
        );
        assert_eq!(text("&я;<b"), ["&я;<b"]);
        assert_eq!(text("<STYLE>é</STYLE>Ü"), ["Ü"]);
        // Each is looked at once, or this takes minutes
        let many = "<a".repeat(1_000_000);
        assert_eq!(text(&many), [many]);
    }
}
