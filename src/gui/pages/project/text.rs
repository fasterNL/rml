//! A description from Modrinth as plain formatted text and pictures.
//!
//! It comes from a stranger: no HTML is shown, and only web addresses are kept.

/// Pictures shown of one description.
const PICTURES: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading(usize, String),
    Text(Vec<Piece>),
    Item(Vec<Piece>),
    Code(String),
    Picture(String),
    Rule,
}

pub fn web(address: &str) -> Option<String> {
    let address = address.split_whitespace().next()?;
    let fine = address.starts_with("https://") || address.starts_with("http://");
    fine.then(|| address.to_string())
}

/// The value of an attribute of an HTML tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.to_ascii_lowercase().find(&format!("{name}="))?;
    let rest = &tag[at + name.len() + 1..];
    let quote = rest.chars().next().filter(|c| "\"'".contains(*c))?;
    rest[1..].split(quote).next()
}

/// HTML as the Markdown that says the same, and without the rest.
fn markdown(line: &str, anchor: &mut Option<String>) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let tag = &rest[start..];
        let is_tag = tag[1..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '/' || c == '!');
        let Some(end) = tag.find('>').filter(|_| is_tag) else {
            out.push('<');
            rest = &tag[1..];
            continue;
        };
        let inside = &tag[1..end];
        let name = inside
            .split([' ', '/'])
            .find(|part| !part.is_empty())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let closing = inside.starts_with('/');
        match name.as_str() {
            "img" => {
                if let Some(source) = attribute(inside, "src") {
                    out.push_str(&format!("![]({source})"));
                }
            }
            "a" if closing => {
                if let Some(link) = anchor.take() {
                    out.push_str(&format!("]({link})"));
                }
            }
            "a" => {
                if let Some(link) = attribute(inside, "href").and_then(web) {
                    out.push('[');
                    *anchor = Some(link);
                }
            }
            "h1" | "h2" | "h3" | "h4" if !closing => out.push_str("## "),
            "li" if !closing => out.push_str("- "),
            _ => {}
        }
        rest = &tag[end + 1..];
    }
    out.push_str(rest);
    out
}

/// The bracket that closes the one before `text`, and the address after it.
fn linked(text: &str) -> Option<(&str, &str, &str)> {
    let mut depth = 1;
    let close = text.char_indices().find_map(|(i, c)| {
        depth += match c {
            '[' => 1,
            ']' => -1,
            _ => 0,
        };
        (depth == 0).then_some(i)
    })?;
    let after = text[close + 1..].strip_prefix('(')?;
    let end = after.find(')')?;
    Some((&text[..close], &after[..end], &after[end + 1..]))
}

fn plain(text: &str) -> String {
    text.replace("**", "").replace("__", "").replace('`', "")
}

/// The pieces of a line, and the pictures in it.
fn inline(line: &str, pieces: &mut Vec<Piece>, pictures: &mut Vec<String>) {
    let mut rest = line;
    let text = |text: &str, pieces: &mut Vec<Piece>| {
        let text = plain(text);
        if !text.is_empty() {
            pieces.push(Piece { text, link: None });
        }
    };
    while let Some(open) = rest.find('[') {
        let Some((inside, address, after)) = linked(&rest[open + 1..]) else {
            text(&rest[..=open], pieces);
            rest = &rest[open + 1..];
            continue;
        };
        if rest[..open].ends_with('!') {
            text(&rest[..open - 1], pieces);
            pictures.extend(web(address));
        } else {
            text(&rest[..open], pieces);
            let mut inner = Vec::new();
            inline(inside, &mut inner, pictures);
            let label: String = inner.into_iter().map(|p| p.text).collect();
            if !label.trim().is_empty() {
                pieces.push(Piece {
                    text: label,
                    link: web(address),
                });
            }
        }
        rest = after;
    }
    text(rest, pieces);
}

/// The lines of [`text`](crate::cli::html::text), where `<` and `*` are only letters.
pub fn of_page(lines: &[String]) -> Vec<Block> {
    let piece = |text: &str| {
        let (text, link) = (text.to_string(), None);
        vec![Piece { text, link }]
    };
    let lines = lines.iter().filter(|line| !line.is_empty());
    let block = |line: &String| match (line.strip_prefix("## "), line.strip_prefix("- ")) {
        (Some(title), _) => Block::Heading(2, title.into()),
        (_, Some(item)) => Block::Item(piece(item)),
        _ => Block::Text(piece(line)),
    };
    lines.map(block).collect()
}

pub fn blocks(lines: &[String]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut code: Option<Vec<&str>> = None;
    let mut anchor = None;
    let mut paragraph: Vec<Piece> = Vec::new();
    let mut pictures = 0;
    let flush = |paragraph: &mut Vec<Piece>, out: &mut Vec<Block>| {
        if paragraph.iter().any(|p| !p.text.trim().is_empty()) {
            out.push(Block::Text(std::mem::take(paragraph)));
        }
        paragraph.clear();
    };
    for line in lines {
        if line.trim_start().starts_with("```") {
            flush(&mut paragraph, &mut out);
            match code.take() {
                Some(code) => out.push(Block::Code(code.join("\n"))),
                None => code = Some(Vec::new()),
            }
            continue;
        }
        if let Some(code) = &mut code {
            code.push(line);
            continue;
        }
        let line = markdown(line, &mut anchor);
        let line = line.trim();
        let marks = line.trim_start_matches('#');
        if line.is_empty() {
            flush(&mut paragraph, &mut out);
        } else if crate::shared::modrinth::is_rule(line) {
            flush(&mut paragraph, &mut out);
            out.push(Block::Rule);
        } else {
            let (mut pieces, mut found) = (Vec::new(), Vec::new());
            let heading = (marks.len() < line.len()).then(|| line.len() - marks.len());
            let item = ["- ", "* ", "+ "].iter().find_map(|m| line.strip_prefix(m));
            let body = match heading {
                Some(_) => marks.trim(),
                None => item.unwrap_or_else(|| line.trim_start_matches('>').trim()),
            };
            inline(body, &mut pieces, &mut found);
            if heading.is_some() || item.is_some() {
                flush(&mut paragraph, &mut out);
            }
            if let Some(level) = heading {
                let title: String = pieces.into_iter().map(|p| p.text).collect();
                if !title.trim().is_empty() {
                    out.push(Block::Heading(level, title));
                }
            } else if item.is_some() {
                out.push(Block::Item(pieces));
            } else if !pieces.is_empty() {
                if !paragraph.is_empty() {
                    paragraph.push(Piece {
                        text: " ".into(),
                        link: None,
                    });
                }
                paragraph.extend(pieces);
            }
            if !found.is_empty() {
                flush(&mut paragraph, &mut out);
                for address in found.into_iter().take(PICTURES - pictures) {
                    pictures += 1;
                    out.push(Block::Picture(address));
                }
            }
        }
    }
    flush(&mut paragraph, &mut out);
    if let Some(code) = code {
        out.push(Block::Code(code.join("\n")));
    }
    out
}
