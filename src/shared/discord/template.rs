//! Lines with places for values, such as `{instance}, {version}`.

use super::super::Outcome;
use super::settings::State;

use State::{Install, Multiplayer, Singleplayer};

const GAME: &[State] = &[Install, Singleplayer, Multiplayer];

/// The names, what they are and the states that have such a value.
pub const VARIABLES: [(&str, &str, &[State]); 13] = [
    ("instance", "instance, or Minecraft without one", GAME),
    ("version", "Minecraft version", GAME),
    ("loader", "mod loader", GAME),
    ("account", "nickname", &State::ALL),
    ("mods", "how many mods are on", GAME),
    ("stage", "what is being installed", &[Install]),
    ("percent", "how much of it is done", &[Install]),
    ("world", "name of the world", &[Singleplayer]),
    ("server", "address of the server", &[Multiplayer]),
    (
        "server_name",
        "its name in your server list",
        &[Multiplayer],
    ),
    ("players", "how many play on the server", &[Multiplayer]),
    ("max", "how many can", &[Multiplayer]),
    (
        "action",
        "Loading, In the menu, Playing, Tabbed out or Away",
        &[Singleplayer, Multiplayer],
    ),
];

const ABSENT: char = '\0';
const PAIRS: [(char, char); 5] = [('(', ')'), ('[', ']'), ('"', '"'), ('«', '»'), ('“', '”')];

enum Part<'a> {
    Text(&'a str),
    Name(&'a str),
}

/// Braces around anything but a word are text.
fn parts(line: &str) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let (mut from, mut at) = (0, 0);
    while let Some(open) = line[at..].find('{').map(|found| at + found) {
        let rest = &line[open + 1..];
        let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
        match end.filter(|&end| end > 0 && rest[end..].starts_with('}')) {
            Some(end) => {
                parts.push(Part::Text(&line[from..open]));
                parts.push(Part::Name(&rest[..end]));
                at = open + end + 2;
                from = at;
            }
            None => at = open + 1,
        }
    }
    parts.push(Part::Text(&line[from..]));
    parts
}

pub fn names(line: &str) -> impl Iterator<Item = &str> {
    parts(line).into_iter().filter_map(|part| match part {
        Part::Name(name) => Some(name),
        Part::Text(_) => None,
    })
}

pub fn check(line: &str, state: State) -> Outcome<()> {
    for name in names(line) {
        let Some((_, _, states)) = VARIABLES.iter().find(|known| known.0 == name) else {
            let known = VARIABLES.iter().filter(|known| known.2.contains(&state));
            let known: Vec<String> = known.map(|known| format!("{{{}}}", known.0)).collect();
            return Err(format!(
                "there is no {{{name}}}; {state} has {}",
                known.join(", ")
            ));
        };
        if !states.contains(&state) {
            let states: Vec<&str> = states.iter().map(|state| state.name()).collect();
            let states = match &states[..] {
                [one] => one.to_string(),
                [first @ .., last] => format!("{} and {last}", first.join(", ")),
                [] => String::new(),
            };
            return Err(format!("{{{name}}} is only for {states}"));
        }
    }
    Ok(())
}

/// The line with its values. An absent one goes together with the brackets or quotes
/// around it and the comma beside it. `None` if all are absent, or if nothing is left.
pub fn fill(line: &str, value: impl Fn(&str) -> Option<String>) -> Option<String> {
    let (mut text, mut values, mut asked) = (String::new(), Vec::new(), 0);
    for part in parts(line) {
        match part {
            Part::Text(part) => text.extend(part.chars().filter(|&c| !stands_for_value(c))),
            Part::Name(name) => {
                asked += 1;
                match value(name).filter(|value| !value.trim().is_empty()) {
                    // Brackets inside a value are none of the line
                    Some(value) => {
                        text.extend(char::from_u32(0xe000 + values.len() as u32));
                        values.push(value);
                    }
                    None => text.push(ABSENT),
                }
            }
        }
    }
    if asked > 0 && values.is_empty() {
        return None;
    }
    if values.len() < asked {
        text = without_absent(&without_groups(text));
    }
    let mut out = String::new();
    for c in text.chars() {
        match values.get((c as usize).wrapping_sub(0xe000)) {
            Some(value) => out.push_str(value),
            None => out.push(c),
        }
    }
    Some(out.trim().to_string()).filter(|out| !out.is_empty())
}

fn stands_for_value(c: char) -> bool {
    c == ABSENT || ('\u{e000}'..='\u{f8ff}').contains(&c)
}

/// The innermost brackets or quotes around `at`.
fn group(text: &str, at: usize) -> Option<std::ops::Range<usize>> {
    let groups = PAIRS.iter().filter_map(|&(open, close)| {
        let from = text[..at].rfind(open)?;
        let to = at + text[at..].find(close)? + close.len_utf8();
        let closed = if open == close {
            text[..at].matches(open).count() % 2 == 0
        } else {
            text[from..at].contains(close)
        };
        (!closed).then_some(from..to)
    });
    groups.max_by_key(|group| group.start)
}

fn without_groups(mut text: String) -> String {
    while let Some(group) = text
        .match_indices(ABSENT)
        .find_map(|(at, _)| group(&text, at))
    {
        text.replace_range(group, &ABSENT.to_string());
    }
    text
}

fn without_absent(text: &str) -> String {
    let separates = |c: char| matches!(c, ',' | ';' | ':' | '·' | '|' | '/' | '-' | '–' | '—');
    let mut pieces = text.split(ABSENT);
    let mut out = pieces.next().unwrap_or_default().trim_end().to_string();
    for piece in pieces {
        let mut piece = piece.trim();
        if out.is_empty() {
            piece = piece.trim_start_matches(|c: char| separates(c) || c.is_whitespace());
        } else if piece.is_empty() || piece.starts_with(separates) {
            let kept = out.trim_end_matches(|c: char| separates(c) || c.is_whitespace());
            out.truncate(kept.len());
        }
        let close = piece.starts_with([',', ';', ':', ')', ']', '.', '!', '?']);
        if !out.is_empty() && !piece.is_empty() && !close {
            out.push(' ');
        }
        out.push_str(piece);
    }
    out
}
