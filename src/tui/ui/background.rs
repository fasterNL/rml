//! Animated particles drawn in empty terminal cells.

use std::f64::consts::TAU;

use ratatui::Frame;
use ratatui::buffer::CellDiffOption;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use super::super::app::{App, Overlay};
use super::super::background::BackgroundEffect;
use super::theme::{Colors, Theme};
use super::widgets::width;

pub fn background_visible(app: &App, theme: Theme) -> bool {
    theme.colors != Colors::None
        && app.size.0 >= super::MIN_SIZE.0
        && app.size.1 >= super::MIN_SIZE.1
        && !matches!(app.overlay, Overlay::Terminal | Overlay::Console)
        && app.active_background() != BackgroundEffect::Off
}

pub(super) fn draw(frame: &mut Frame, area: Rect, app: &App, theme: Theme) {
    if !background_visible(app, theme) {
        return;
    }

    let columns = usize::from(area.width);
    let rows = usize::from(area.height);
    let tick = app.animation;
    let buffer = frame.buffer_mut();
    let bright = theme.role("background_effects");
    let dim = bright.add_modifier(Modifier::DIM);

    let mut paint = |column: usize, row: usize, glyph: &str, lit: bool| {
        let x = area.x + column as u16;
        let y = area.y + row as u16;
        let cell = &buffer[(x, y)];
        if cell.diff_option == CellDiffOption::Skip || cell.symbol() != " " {
            return;
        }
        if x > area.x {
            let previous = buffer[(x - 1, y)].symbol();
            let between_words =
                previous != " " && x + 1 < area.right() && buffer[(x + 1, y)].symbol() != " ";
            // A wide character's continuation cell can look empty.
            if between_words || width(previous) > 1 {
                return;
            }
        }
        buffer[(x, y)]
            .set_symbol(glyph)
            .set_style(if lit { bright } else { dim });
    };

    match app.active_background() {
        BackgroundEffect::Off => {}
        BackgroundEffect::Stars => {
            let glyphs = ["·", "✦", "⋆", "·", "✧", "∘"];
            for n in 0..28 {
                let column = (n * 37 + tick / (n % 5 + 2)) % columns;
                let row = (n * 17 + tick / (n % 7 + 4)) % rows;
                let glyph = glyphs[(n + tick / (n % 4 + 4)) % glyphs.len()];
                paint(column, row, glyph, false);
            }
        }
        BackgroundEffect::EnderRain => {
            for n in 0..24 {
                let fall = (n * 13 + tick / (n % 3 + 1)) % (rows + 3);
                for (tail, glyph) in ["╲", "╲", "·"].into_iter().enumerate() {
                    if let Some(row) = fall.checked_sub(tail).filter(|&row| row < rows) {
                        let column = (n * 37 + row / 2) % columns;
                        paint(column, row, glyph, tail == 0);
                    }
                }
            }
        }
        BackgroundEffect::Fireflies => {
            let phase = (tick % 1440) as f64 * TAU / 1440.0;
            for n in 0..20 {
                let drift = phase * (n % 3 + 2) as f64 + n as f64 * 2.4;
                let pulse = (phase * (n % 4 + 4) as f64 + n as f64 * 1.7).sin();
                if pulse < -0.35 {
                    continue;
                }

                let x = (n * 41) as isize + (drift.sin() * 5.0).round() as isize;
                let y = (n * 23) as isize + (drift.cos() * 2.0).round() as isize;
                let column = x.rem_euclid(columns as isize) as usize;
                let row = y.rem_euclid(rows as isize) as usize;
                let lit = pulse > 0.55;
                paint(column, row, if lit { "✧" } else { "·" }, lit);
            }
        }
        BackgroundEffect::Snow => {
            let phase = (tick % 720) as f64 * TAU / 720.0;
            for n in 0..30 {
                let row = (n * 19 + tick / (n % 4 + 3)) % rows;
                let sway = (phase * (n % 3 + 1) as f64 + n as f64).sin() * 4.0;
                let column = ((n * 41) as isize + sway.round() as isize)
                    .rem_euclid(columns as isize) as usize;
                let large = n % 5 == 0;
                paint(column, row, if large { "❄" } else { "·" }, large);
            }
        }
    }
}
