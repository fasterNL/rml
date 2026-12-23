//! `rml tui`: the terminal interface.
//!
//! State and key handling are in [`app`], drawing in [`ui`], and the work on
//! `rmlib` in [`tasks`]. The game is started by `rml play` on the normal screen,
//! so that whatever the installers and the game print cannot damage the interface.

mod app;
mod process;
mod tasks;
mod terminal;
#[cfg(test)]
mod tests;
mod text;
mod ui;

pub use terminal::run;
