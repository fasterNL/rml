//! The card in text, for terminals.

use super::super::text::sanitize;
use super::card::Card;

pub fn draw(card: &Card, with_links: bool) -> Vec<String> {
    let mut left = Vec::new();
    left.extend(card.large.as_ref().map(|large| format!("[{}]", large.name)));
    left.extend(card.small.as_ref().map(|small| format!("({})", small.name)));
    let mut right = vec!["Playing rml".to_string()];
    right.extend(card.lines.iter().flatten().map(|line| sanitize(line)));
    if card.time {
        right.push("12:34 elapsed".into());
    }
    let wide = left.iter().map(String::len).max().unwrap_or(0);
    let gap = if wide == 0 { "" } else { "  " };
    // The pictures are beside the lines, not beside the name
    left.insert(0, String::new());
    let rows = left.len().max(right.len());
    let cell = |column: &[String], row: usize| column.get(row).cloned().unwrap_or_default();
    let mut out: Vec<String> = (0..rows)
        .map(|row| format!("{:<wide$}{gap}{}", cell(&left, row), cell(&right, row)))
        .map(|line| line.trim_end().to_string())
        .collect();
    out.extend(card.buttons.iter().map(|(text, link)| {
        let link = if with_links {
            format!("  {link}")
        } else {
            String::new()
        };
        format!("[ {} ]{link}", sanitize(text))
    }));
    out
}
