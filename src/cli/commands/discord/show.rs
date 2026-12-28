use musutils::types::Status;
use serde_json::{Value, json};

use crate::shared::discord::{Facts, Field, Key, Look, Settings, State, card_of, draw, obstacles};
use crate::shared::text::sanitize;

pub fn warn_obstacles(settings: &Settings) {
    for problem in &settings.problems {
        eprintln!("{}: {}", Status::Warn.for_stderr(), sanitize(problem));
    }
    for obstacle in obstacles(settings) {
        eprintln!("{}: nothing is shown: {obstacle}", Status::Inf.for_stderr());
    }
}

fn value(look: &Look, field: Field) -> String {
    match field {
        Field::Line1 | Field::Line2 => look.line(field).to_string(),
        Field::Large | Field::Small => look.picture(field).to_string(),
        Field::Time => look.time.to_string(),
        Field::Button1 | Field::Button2 => match look.button(field) {
            Some(button) => format!("{} -> {}", button.text(), button.opens.name()),
            None => "none".into(),
        },
    }
}

fn status(settings: &Settings, state: State) -> String {
    if !settings.is_off(state) {
        return "on".into();
    }
    match settings.shown_as(state) {
        Some(shown) => format!("off, {shown} is shown instead"),
        None => "off, nothing is shown instead".into(),
    }
}

pub fn settings() {
    let settings = Settings::read();
    let on = if settings.enabled { "on" } else { "off" };
    println!("Discord activity: {on}");
    for state in State::ALL {
        let look = settings.look(state);
        println!("\n{state}: {}", status(&settings, state));
        for field in Field::ALL {
            let changed = if look.own.contains(&field) {
                " (changed)"
            } else {
                ""
            };
            println!("  {:<8} {}{changed}", field.name(), value(look, field));
        }
    }
    println!("\ncommon to all states:");
    for key in Key::ALL {
        println!("  {:<13} {}", key.name(), settings.key(key));
    }
    warn_obstacles(&settings);
}

pub fn json() {
    let settings = Settings::read();
    let states = State::ALL.map(|state| {
        let look = settings.look(state);
        let changed: Vec<&str> = look.own.iter().map(|field| field.name()).collect();
        let button = |field| {
            let button = look.button(field);
            button.map(|b| json!({"text": b.text(), "opens": b.opens.name()}))
        };
        let look = json!({
            "on": !settings.is_off(state),
            "shown_as": settings.shown_as(state).map(State::name),
            "line1": look.lines[0],
            "line2": look.lines[1],
            "large": look.large.as_ref().map(|picture| picture.name()),
            "small": look.small.as_ref().map(|picture| picture.name()),
            "time": look.time,
            "button1": button(Field::Button1),
            "button2": button(Field::Button2),
            "changed": changed,
        });
        (state.name().to_string(), look)
    });
    let shown = json!({
        "enabled": settings.enabled,
        "states": Value::Object(states.into_iter().collect()),
        "hide_address": settings.hide_address,
        "hide_world": settings.hide_world,
        "hide_nick": settings.hide_nick,
        "idle": settings.idle,
        "obstacles": obstacles(&settings),
        "problems": settings.problems,
    });
    println!("{shown}");
}

pub fn preview(state: Option<State>) {
    let settings = Settings::read();
    let states = state.map_or(State::ALL.to_vec(), |state| vec![state]);
    for (index, &state) in states.iter().enumerate() {
        if index > 0 {
            println!();
        }
        if settings.is_off(state) {
            println!("{state} ({})", status(&settings, state));
        } else {
            println!("{state}");
        }
        for line in draw(&card_of(&settings, state, &Facts::example()), true) {
            println!("  {line}");
        }
    }
}
