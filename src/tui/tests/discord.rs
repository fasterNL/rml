//! The screen of the Discord activity.

use serde_json::json;

use super::draw::text;
use super::*;
use crate::shared::discord::{Draft, Field, Key, State};

/// Opened from the settings, with this file.
fn opened(stored: serde_json::Value) -> App {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('7'));
    let Effect::LoadSettings(n) = effects[0] else {
        panic!("{effects:?}");
    };
    let row = SettingRow {
        key: "discord",
        about: "Discord activity",
        configured: "off".into(),
        effective: "off".into(),
        default: "off".into(),
        exists: true,
        writable: true,
        ..SettingRow::default()
    };
    app.on_reply(Reply::Settings(n, Ok(vec![row])));
    let effects = press(&mut app, KeyCode::Enter);
    let [Effect::LoadDiscord(n)] = effects[..] else {
        panic!("{effects:?}");
    };
    app.on_reply(Reply::Discord(n, Ok(Box::new(Draft::of(stored)))));
    app
}

pub fn states() -> Vec<(&'static str, App)> {
    let on = json!({"enabled": true, "off": ["multiplayer"]});
    let mut wrong = opened(on.clone());
    press(&mut wrong, KeyCode::Tab);
    press(&mut wrong, KeyCode::Down);
    typed(&mut wrong, &"漢{server}".repeat(40));
    let mut server = opened(on);
    press(&mut server, KeyCode::BackTab);
    vec![
        ("discord", opened(json!({}))),
        ("discord, wrong", wrong),
        ("discord, server", server),
    ]
}

fn view(app: &App) -> &DiscordView {
    match &app.overlay {
        Overlay::Discord(view) => view,
        other => panic!("{other:?}"),
    }
}

/// The settings that Enter saves.
fn saved(app: &mut App) -> Draft {
    match &press(app, KeyCode::Enter)[..] {
        [Effect::SaveDiscord(draft)] => (**draft).clone(),
        other => panic!("{other:?}"),
    }
}

fn clear(app: &mut App) {
    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
}

fn down(app: &mut App, times: usize) {
    for _ in 0..times {
        press(app, KeyCode::Down);
    }
}

#[test]
fn the_card_follows_what_is_typed() {
    let mut app = opened(json!({"enabled": true}));
    for _ in 0..3 {
        press(&mut app, KeyCode::Tab);
    }
    for (width, height) in [(140, 34), (80, 34)] {
        let shown = text(&mut app, width, height);
        for wanted in ["singleplayer", "World \"Valley\"", "[cover]", "Get modpack"] {
            assert!(shown.contains(wanted), "{wanted}\n{shown}");
        }
    }
    down(&mut app, 2);
    clear(&mut app);
    typed(&mut app, "At {world} q?");
    let shown = text(&mut app, 140, 34);
    assert!(shown.contains("At Valley q?"), "{shown}");
    down(&mut app, 1);
    press(&mut app, KeyCode::Left);
    let draft = &view(&app).draft;
    let look = draft.settings().look(State::Singleplayer);
    assert_eq!(look.picture(Field::Large), "player");
    let draft = saved(&mut app);
    let look = draft.settings().look(State::Singleplayer);
    assert_eq!(look.line(Field::Line2), "At {world} q?");
    assert!(matches!(app.overlay, Overlay::None));
}

#[test]
fn what_cannot_be_used_is_said_and_not_saved() {
    let mut app = opened(json!({"enabled": true}));
    press(&mut app, KeyCode::Tab);
    down(&mut app, 1);
    typed(&mut app, " {server}");
    let shown = text(&mut app, 140, 34);
    assert!(shown.contains("only for multiplayer"), "{shown}");
    // The card has what could be used last
    let look = view(&app).draft.settings().look(State::Launcher);
    assert_eq!(look.line(Field::Line1), "In the launcher {server");
    press(&mut app, KeyCode::Tab);
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert_eq!((view(&app).page, view(&app).row), (1, 1));
    let reset = KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL);
    app.on_key(reset);
    assert_eq!(view(&app).current().input.text(), "In the launcher");
    assert!(view(&app).current().error.is_none());
    // Without a text there is no line
    clear(&mut app);
    let draft = saved(&mut app);
    let look = draft.settings().look(State::Launcher);
    assert_eq!(look.lines[0], None);
}

#[test]
fn switches_and_buttons_are_changed() {
    let mut app = opened(json!({}));
    press(&mut app, KeyCode::Char(' '));
    down(&mut app, 1);
    press(&mut app, KeyCode::Right);
    down(&mut app, 3);
    press(&mut app, KeyCode::Backspace);
    // The last state, whose card is replaced once it is off
    press(&mut app, KeyCode::BackTab);
    while view(&app).row != 0 {
        press(&mut app, KeyCode::Up);
    }
    press(&mut app, KeyCode::Char(' '));
    let shown = text(&mut app, 140, 34);
    assert!(shown.contains("Off: singleplayer is shown"), "{shown}");
    down(&mut app, 6);
    typed(&mut app, "Our site");
    down(&mut app, 1);
    clear(&mut app);
    assert!(view(&app).current().error.is_some());
    app.on_paste("https://example.org");
    assert!(view(&app).current().error.is_none());
    let draft = saved(&mut app);
    let settings = draft.settings();
    assert!(settings.enabled && settings.hide_address);
    assert_eq!(settings.key(Key::Idle), 1);
    assert!(settings.is_off(State::Multiplayer));
    let button = settings.look(State::Multiplayer).button(Field::Button1);
    let button = button.unwrap();
    assert_eq!(button.text(), "Our site");
    assert_eq!(button.opens.name(), "https://example.org");
}

#[test]
fn escape_and_an_untouched_screen_save_nothing() {
    let mut app = opened(json!({}));
    press(&mut app, KeyCode::Char(' '));
    assert!(press(&mut app, KeyCode::Esc).is_empty());
    assert!(matches!(app.overlay, Overlay::None));
    let mut app = opened(json!({}));
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert!(matches!(app.overlay, Overlay::None));
}
