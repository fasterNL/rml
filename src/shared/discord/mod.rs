//! What Discord shows while rml or a game of it runs.

mod card;
#[cfg(any(feature = "tui", feature = "gui"))]
mod draft;
mod drawing;
#[cfg(any(feature = "tui", feature = "gui"))]
mod form;
mod game;
mod launcher;
mod links;
mod lookup;
mod names;
mod settings;
mod template;
#[cfg(test)]
mod tests;
mod turn;

use std::path::PathBuf;

use rmlib::extra::discord::{Presence, discord_is_open};

use super::Outcome;

#[cfg(feature = "gui")]
pub use card::{Card, Shown};
pub use card::{Facts, card_of};
#[cfg(any(feature = "tui", feature = "gui"))]
pub use draft::Draft;
pub use drawing::draw;
#[cfg(any(feature = "tui", feature = "gui"))]
pub use form::{Cell, Entry, Form};
pub use game::Game;
#[cfg(any(feature = "tui", feature = "gui"))]
pub use launcher::{Launcher, touched};
#[cfg(feature = "gui")]
pub use settings::NONE;
pub use settings::{BUTTONS, Change, Field, Key, Look, PICTURES, Settings, State, change};
pub use template::VARIABLES;
#[cfg(any(feature = "tui", feature = "gui"))]
pub use turn::hand_over;

/// The "Application ID" on <https://discord.com/developers/applications>. Without one
/// nothing is shown.
const APPLICATION: Option<u64> = None;
/// Another application, such as one to try things with.
const APPLICATION_VARIABLE: &str = "RML_DISCORD_APP_ID";
/// The pipe or socket of a Discord that is not found by itself.
const PIPE_VARIABLE: &str = "RML_DISCORD_PIPE";

fn application() -> Outcome<u64> {
    let given = std::env::var_os(APPLICATION_VARIABLE).filter(|value| !value.is_empty());
    match given {
        Some(id) => id
            .to_str()
            .and_then(|id| id.trim().parse().ok())
            .ok_or_else(|| format!("{APPLICATION_VARIABLE} is not the number of an application")),
        None => APPLICATION.ok_or_else(|| "this build of rml has no Discord application".into()),
    }
}

fn pipe() -> Option<PathBuf> {
    let pipe = std::env::var_os(PIPE_VARIABLE).filter(|value| !value.is_empty());
    pipe.map(PathBuf::from)
}

fn presence() -> Option<Presence> {
    let application = application().ok()?;
    Some(match pipe() {
        Some(pipe) => Presence::at(application, pipe),
        None => Presence::new(application),
    })
}

pub fn obstacles(settings: &Settings) -> Vec<String> {
    let mut out = Vec::new();
    if !settings.enabled {
        out.push("the activity is off, `rml discord enable` turns it on".into());
    }
    out.extend(application().err());
    if !discord_is_open(pipe().as_deref()) {
        out.push("Discord is not running".into());
    }
    out
}
