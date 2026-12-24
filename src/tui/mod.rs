//! `rml tui`: the terminal interface.
//!
//! State and key handling are in [`app`], drawing in [`ui`], and the work on
//! `rmlib` in [`tasks`]. Whatever has no screen of its own is a form made from
//! the clap definition of the command ([`form`]) and runs as a child `rml`: the
//! handlers end their process, and what they print cannot damage the interface.
//! The game and commands that ask questions get the normal screen.

// What these two show and ask for stays declared in builds without them
#![cfg_attr(not(all(feature = "ely", feature = "resman-worlds")), allow(dead_code))]

mod app;
pub mod args;
mod background;
mod form;
mod images;
mod input;
mod probe;
mod process;
#[cfg(unix)]
mod pty;
mod suggest;
mod tasks;
mod terminal;
#[cfg(test)]
mod tests;
mod text;
mod ui;

pub use terminal::run;
