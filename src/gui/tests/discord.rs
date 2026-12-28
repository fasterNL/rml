//! The page of the Discord activity and its part of the settings. Nothing connects to
//! Discord, and the settings are those of the directory of the test.

use std::path::PathBuf;

use iced::{Rectangle, Size};
use image::RgbaImage;
use serde_json::{Value, json};

use super::Bench;
use crate::gui::app::Message;
use crate::gui::pages;
use crate::gui::pages::testing::CommandsMessage;
use crate::gui::pages::testing_discord::{DiscordMessage as M, PartMessage, SettingsMessage};
use crate::gui::route::{Route, Section};
use crate::gui::strings::{self, discord as words};
use crate::gui::widgets::feedback::Kind;
use crate::shared::discord::{
    BUTTONS, Cell, Change, Draft, Field, Form, Key, PICTURES, Settings, State, VARIABLES,
};
use crate::shared::form::Form as CommandForm;

const WIDE: Size = Size::new(1280.0, 800.0);
const SMALL: Size = Size::new(960.0, 640.0);

fn file(bench: &Bench) -> PathBuf {
    bench.dir.path().join("config/discord.json")
}

fn stored(bench: &Bench) -> Value {
    serde_json::from_slice(&std::fs::read(file(bench)).unwrap()).unwrap()
}

/// With these settings, and the page shown.
async fn opened(prefs: &str, stored: &Value) -> Bench {
    let mut bench = Bench::new(prefs);
    std::fs::create_dir_all(bench.dir.path().join("config")).unwrap();
    std::fs::write(file(&bench), stored.to_string()).unwrap();
    bench.run(Message::Go(Route::Discord)).await;
    bench
}

impl Bench {
    async fn discord(&mut self, message: M) {
        let message = pages::Message::Discord(message);
        self.run(Message::Page(message)).await;
    }

    async fn type_in(&mut self, cell: Cell, text: &str) {
        self.discord(M::Typed(cell, text.into())).await;
    }

    fn form(&mut self) -> &Form {
        self.app.pages.discord().form()
    }

    fn is_changed(&mut self, cell: Cell) -> bool {
        self.app.pages.discord().is_changed(cell)
    }
}

fn line(state: State, field: Field) -> Cell {
    Cell::Line(state, field)
}

const WORLD: Cell = Cell::Line(State::Singleplayer, Field::Line2);

#[tokio::test(flavor = "multi_thread")]
async fn only_save_writes_and_what_is_not_known_stays() {
    let before = json!({
        "enabled": true,
        "later": {"x": 1},
        "states": {"singleplayer": {"line3": "?"}, "racing": {"line1": "Go"}},
    });
    let mut bench = opened("{}", &before).await;
    bench.discord(M::Page(3)).await;
    assert!(!bench.app.pages.discord().is_unsaved());
    bench.type_in(WORLD, "At {world}").await;
    bench.discord(M::Flip(Cell::Key(Key::HideNick))).await;
    assert!(bench.app.pages.discord().is_unsaved());
    assert_eq!(stored(&bench), before);
    bench.discord(M::Save).await;
    let mut wanted = before;
    wanted["states"]["singleplayer"]["line2"] = json!("At {world}");
    wanted["hide_nick"] = json!(true);
    assert_eq!(stored(&bench), wanted);
    assert!(!bench.app.pages.discord().is_unsaved());
    // The page stays where it was
    assert_eq!(bench.form().state(), State::Singleplayer);
    assert_eq!(bench.app.toasts.last().unwrap().toast.kind, Kind::Success);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_value_of_another_state_is_refused() {
    let before = json!({"enabled": true});
    let mut bench = opened("{}", &before).await;
    bench.discord(M::Page(3)).await;
    bench.type_in(WORLD, "On {world}").await;
    bench.type_in(WORLD, "On {server}").await;
    let form = bench.form();
    let error = form.entry(WORLD).unwrap().error.clone().unwrap();
    let state = words::state(State::Multiplayer);
    let said = words::wrong(&error);
    assert!(said.contains("{server}") && said.contains(state), "{said}");
    // The card has what could be used last
    let look = form.draft.settings().look(State::Singleplayer);
    assert_eq!(look.line(Field::Line2), "On {world}");
    bench.discord(M::Page(0)).await;
    bench.discord(M::Save).await;
    assert_eq!(stored(&bench), before);
    // It leads to what is wrong
    assert_eq!(bench.form().state(), State::Singleplayer);
    bench.type_in(WORLD, "").await;
    bench.discord(M::Save).await;
    assert_eq!(stored(&bench)["states"]["singleplayer"]["line2"], "none");
    let entry = bench.form().entry(WORLD).unwrap();
    assert!(entry.input.is_empty() && entry.error.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn values_are_put_into_their_line() {
    let mut bench = opened("{}", &json!({})).await;
    let cell = line(State::Multiplayer, Field::Line1);
    bench.discord(M::Page(4)).await;
    bench.discord(M::Menu(Some(cell))).await;
    bench.discord(M::Insert(cell, "server_name")).await;
    let form = bench.form();
    let text = form.entry(cell).unwrap().input.text();
    assert_eq!(text, "{instance}, {version} {server_name}");
    let other = line(State::Multiplayer, Field::Line2);
    assert!(!bench.is_changed(other) && bench.is_changed(cell));
    // All that are offered are taken
    for state in State::ALL {
        let cell = line(state, Field::Line1);
        bench.type_in(cell, "").await;
        for (name, _, _) in VARIABLES.iter().filter(|known| known.2.contains(&state)) {
            bench.discord(M::Insert(cell, name)).await;
            assert!(bench.form().entry(cell).unwrap().error.is_none(), "{name}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn defaults_come_back_for_a_field_a_state_and_all() {
    let own = json!({
        "enabled": true, "hide_world": true, "idle": 3,
        "states": {
            "launcher": {"line1": "Hi", "time": false},
            "install": {"button1": {"text": "Site", "opens": "https://example.org"}},
        },
    });
    let mut bench = opened("{}", &own).await;
    bench.discord(M::Page(1)).await;
    bench.discord(M::Default(Cell::Time(State::Launcher))).await;
    assert!(!bench.is_changed(Cell::Time(State::Launcher)));
    assert!(bench.is_changed(line(State::Launcher, Field::Line1)));
    bench.discord(M::Defaults(false)).await;
    assert!(!bench.is_changed(line(State::Launcher, Field::Line1)));
    assert!(bench.is_changed(Cell::Opens(State::Install, Field::Button1)));
    bench.discord(M::Defaults(true)).await;
    bench.discord(M::Save).await;
    // Switches have no default
    let settings = Settings::of(&stored(&bench));
    let mut wanted = Settings::default();
    wanted.enabled = true;
    assert_eq!(settings, wanted);
    bench
        .type_in(line(State::Launcher, Field::Line1), "Ho")
        .await;
    bench.discord(M::Discard).await;
    assert!(!bench.app.pages.discord().is_unsaved());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_put_back_by_hand_is_not_kept() {
    let mut bench = opened("{}", &json!({"enabled": true})).await;
    let time = Cell::Time(State::Launcher);
    let button = Cell::Text(State::Launcher, Field::Button1);
    for (cell, usual) in [(WORLD, "World \"{world}\""), (button, "")] {
        bench.type_in(cell, "Mine").await;
        assert!(bench.is_changed(cell) && bench.app.pages.discord().is_unsaved());
        bench.type_in(cell, usual).await;
        assert!(!bench.is_changed(cell));
    }
    bench.discord(M::Flip(time)).await;
    assert!(bench.is_changed(time));
    bench.discord(M::Flip(time)).await;
    assert!(!bench.is_changed(time));
    assert!(!bench.app.pages.discord().is_unsaved());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_state_that_is_off_stays_off() {
    let mut bench = opened("{}", &json!({"off": ["launcher"]})).await;
    bench.discord(M::Flip(Cell::Switch(None))).await;
    // Switched on by a command meanwhile
    let wanted = json!({"enabled": true, "off": ["launcher"]});
    std::fs::write(file(&bench), wanted.to_string()).unwrap();
    bench.discord(M::Save).await;
    assert_eq!(stored(&bench), wanted);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_is_typed_and_checked() {
    let mut bench = opened("{}", &json!({})).await;
    let (large, opens) = (
        Cell::Picture(State::Launcher, Field::Large),
        Cell::Opens(State::Launcher, Field::Button2),
    );
    for cell in [large, opens] {
        bench.discord(M::Link(cell)).await;
        let entry = bench.form().entry(cell).unwrap();
        let error = entry.error.clone().unwrap();
        assert!(words::wrong(&error).contains("https://"));
        bench.type_in(cell, "https://example.org/a.png").await;
        assert!(bench.form().entry(cell).unwrap().error.is_none());
    }
    let look = bench.form().draft.settings().look(State::Launcher).clone();
    assert_eq!(look.picture(Field::Large), "https://example.org/a.png");
    let button = look.button(Field::Button2).unwrap();
    assert_eq!(button.opens.name(), "https://example.org/a.png");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_typed_stays_when_the_page_is_opened_again() {
    let mut bench = opened("{}", &json!({})).await;
    bench.type_in(WORLD, "Mine").await;
    bench
        .run(Message::Go(Route::Section(Section::Settings)))
        .await;
    // Changed by a command meanwhile
    std::fs::write(file(&bench), r#"{"hide_nick": true}"#).unwrap();
    bench.run(Message::Back).await;
    assert_eq!(bench.form().entry(WORLD).unwrap().input.text(), "Mine");
    bench.discord(M::Save).await;
    let stored = stored(&bench);
    assert_eq!(stored["hide_nick"], true);
    assert_eq!(stored["states"]["singleplayer"]["line2"], "Mine");
    assert!(bench.form().draft.settings().hide_nick);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_cannot_be_written_is_said_and_kept() {
    let mut bench = opened("{}", &json!({})).await;
    bench.type_in(WORLD, "Mine").await;
    // No file can take the place of a directory
    std::fs::remove_file(file(&bench)).unwrap();
    std::fs::create_dir(file(&bench)).unwrap();
    bench.discord(M::Save).await;
    assert_eq!(bench.app.toasts.last().unwrap().toast.kind, Kind::Error);
    assert!(bench.app.pages.discord().is_unsaved());
    assert_eq!(bench.form().entry(WORLD).unwrap().input.text(), "Mine");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_settings_switch_it_at_once() {
    let mut bench = opened("{}", &json!({"off": ["launcher"], "later": 1})).await;
    let settings = Route::Section(Section::Settings);
    bench.run(Message::Go(settings.clone())).await;
    let part = |message| Message::Page(pages::Message::Settings(message));
    let switch = |on| part(SettingsMessage::Discord(PartMessage::Switch(on)));
    bench.run(switch(true)).await;
    let wanted = json!({"enabled": true, "off": ["launcher"], "later": 1});
    assert_eq!(stored(&bench), wanted);
    bench.run(switch(false)).await;
    assert_eq!(stored(&bench)["enabled"], false);
    bench
        .run(part(SettingsMessage::Discord(PartMessage::Open)))
        .await;
    assert_eq!(bench.app.route, Route::Discord);
    assert_eq!(bench.app.route.section(), Section::Settings);
    bench.run(Message::Back).await;
    assert_eq!(bench.app.route, settings);
}

#[test]
fn every_choice_and_every_error_has_a_text() {
    let (state, field) = (State::Singleplayer, Field::Line1);
    for (name, _) in PICTURES {
        let cell = Cell::Picture(state, Field::Large);
        assert!(!words::choice(cell, name, "").is_empty(), "{name}");
    }
    for state in State::ALL {
        for field in [Field::Button1, Field::Button2] {
            let cell = Cell::Opens(state, field);
            let names = BUTTONS.iter().map(|(name, _)| name.to_string());
            for name in names.chain(["modpack or rml".to_string()]) {
                assert!(!words::choice(cell, &name, "").is_empty(), "{name}");
            }
        }
    }
    for (name, _, _) in VARIABLES {
        assert!(!words::value(name, "").is_empty(), "{name}");
    }
    for key in Key::ALL {
        assert!(!words::key(key).1.is_empty(), "{}", key.name());
    }
    let long = "x".repeat(200);
    let button = |words: &[&str]| Change::field(state, Field::Button1, words);
    for (made, wanted) in [
        (
            Change::field(state, field, &["{server}"]),
            "{server} is only for: Multiplayer.",
        ),
        (
            Change::field(state, field, &["{percent} {stage}"]),
            "{percent} is only for: Installation.",
        ),
        (
            Change::field(State::Launcher, field, &["{action}"]),
            "{action} is only for: Singleplayer, Multiplayer.",
        ),
        (
            Change::field(state, field, &["{server_nam}"]),
            "There is no {server_nam}.",
        ),
        (
            Change::field(state, field, &[&long]),
            "At most 128 characters.",
        ),
        (button(&[&long, "rml"]), "At most 32 characters."),
        (button(&[" ", "rml"]), "The text cannot be empty."),
        (
            Change::field(state, field, &["a\tb"]),
            "Line breaks and control characters are not allowed.",
        ),
        (
            Change::field(state, Field::Large, &["https: //x"]),
            "A link starts with https:// and has at most 256 characters.",
        ),
        (
            button(&["http://example.org"]),
            "A link starts with https:// and has at most 512 characters.",
        ),
        (
            Change::key(Key::Idle, "soon: 5"),
            "A whole number from 0 to 1440.",
        ),
    ] {
        let error = made.unwrap_err();
        match strings::off() {
            "Off" => assert_eq!(words::wrong(&error), wanted),
            _ => assert_ne!(words::wrong(&error), error),
        }
    }
    assert_eq!(words::wrong("disk\u{1b}[31m full"), "disk full");
    let reason = "this build of rml has no Discord application";
    assert_eq!(words::not_shown(reason), words::no_application());
    assert!(words::not_shown("no luck").ends_with("no luck"));
}

/// The page in the states it can be in.
#[tokio::test(flavor = "multi_thread")]
async fn the_page_is_drawn() {
    for mode in ["dark", "light"] {
        let prefs = format!(r#"{{ "mode": "{mode}" }}"#);
        let name = |what: &str| format!("{mode}/discord{what}");
        let on = json!({"enabled": true});
        let mut bench = opened(&prefs, &on).await;
        let mut seen = Vec::new();
        for page in 0..=State::ALL.len() {
            bench.discord(M::Page(page)).await;
            for size in [WIDE, SMALL] {
                let picture = bench.picture(size).await;
                super::save(&picture, &name(&format!("-{page}")));
                assert!(!seen.contains(&picture), "{page}");
                seen.push(picture);
            }
        }
        let mut shoot = async |bench: &mut Bench, what: &str| {
            for size in [WIDE, SMALL] {
                let picture = bench.picture(size).await;
                super::save(&picture, &name(what));
                assert!(!seen.contains(&picture), "{what}");
                seen.push(picture);
            }
            let tiny = Size::new(720.0, 480.0);
            super::save(&bench.picture(tiny).await, &name(what));
            // Much smaller than allowed, and nothing may panic
            bench.picture(Size::new(240.0, 120.0)).await;
        };
        let state = State::Singleplayer;
        bench.discord(M::Page(3)).await;
        bench.discord(M::Menu(Some(WORLD))).await;
        shoot(&mut bench, "-values").await;
        bench.discord(M::Menu(None)).await;
        bench.type_in(WORLD, "At {world} on {server}").await;
        let link = Cell::Opens(state, Field::Button1);
        bench.discord(M::Link(link)).await;
        bench.type_in(link, "http://example.org").await;
        let small = Cell::Picture(state, Field::Small);
        bench.discord(M::Link(small)).await;
        shoot(&mut bench, "-wrong").await;
        bench.type_in(WORLD, "At {world}").await;
        bench.type_in(link, "https://example.org").await;
        let text = Cell::Text(state, Field::Button1);
        bench.type_in(text, "Our site").await;
        bench.type_in(small, "https://example.org/me.png").await;
        shoot(&mut bench, "-changed").await;

        let off = json!({"enabled": true, "off": ["multiplayer"], "hide_address": true});
        let mut bench = opened(&prefs, &off).await;
        bench.discord(M::Page(4)).await;
        shoot(&mut bench, "-off").await;
        // With all of it off the states have no switches
        bench.discord(M::Flip(Cell::Switch(None))).await;
        shoot(&mut bench, "-all-off").await;
        let mut bench = opened(&prefs, &on).await;
        let reasons = [
            "this build of rml has no Discord application",
            "Discord is not running",
        ];
        let draft = Draft::of(on.clone());
        bench.app.pages.discord().know(draft, &reasons);
        shoot(&mut bench, "-reasons").await;
        bench.app.pages.discord().forget();
        shoot(&mut bench, "-loading").await;
    }
}

/// Where the card is, by the colour of its ground.
fn card_in(picture: &RgbaImage, ground: [u8; 3]) -> Rectangle<u32> {
    let (width, height) = picture.dimensions();
    let own = |x: &u32, y| picture.get_pixel(*x, y).0[..3] == ground;
    // A few pixels of this colour are elsewhere too
    let full = |y: &u32| (0..width).filter(|x| own(x, *y)).count() > 200;
    let top = (0..height).find(full).expect("a card");
    let bottom = (0..height).rfind(full).unwrap();
    // Below the round corners and above the text
    let row = top + 12;
    let x = (0..width - 200).find(|x| (*x..x + 200).all(|x| own(&x, row)));
    let x = x.expect("a card");
    Rectangle {
        x,
        y: top,
        width: (x..width).take_while(|x| own(x, row)).count() as u32,
        height: bottom - top + 1,
    }
}

/// It is the card of Discord in every theme, and what is long does not make it larger.
#[tokio::test(flavor = "multi_thread")]
async fn the_card_looks_as_in_discord() {
    for (mode, ground) in [("dark", [35, 36, 40]), ("light", [242, 243, 245])] {
        for density in ["compact", "comfortable"] {
            let prefs = json!({"mode": mode, "density": density, "font": "mono"});
            let mut bench = opened(&prefs.to_string(), &json!({"enabled": true})).await;
            bench.discord(M::Page(4)).await;
            let mut seen = Vec::new();
            for what in ["short", "long"] {
                // The last is the smallest window at a large scale
                for (width, height) in [(1280, 800), (960, 800), (560, 2100)] {
                    let size = Size::new(width as f32, height as f32);
                    let picture = bench.picture(size).await;
                    let name = format!("{mode}/discord-card-{density}-{what}");
                    super::save(&picture, &name);
                    seen.push(card_in(&picture, ground).height);
                }
                let state = State::Multiplayer;
                let long = "Много слов ".repeat(11);
                for field in [Field::Line1, Field::Line2] {
                    bench.type_in(line(state, field), &long).await;
                }
                let text = Cell::Text(state, Field::Button1);
                bench.type_in(text, &"W".repeat(32)).await;
            }
            assert_eq!(seen[..3], seen[3..], "{mode} {density}");
        }
    }
}

/// Rather a column less than a card that is squeezed.
#[tokio::test(flavor = "multi_thread")]
async fn the_card_has_its_full_width() {
    let mut bench = opened(r#"{ "mode": "dark" }"#, &json!({"enabled": true})).await;
    bench.discord(M::Page(4)).await;
    let mut squeezed = Vec::new();
    for width in (720..=1600).step_by(40) {
        let picture = bench.picture(Size::new(width as f32, 1700.0)).await;
        let card = card_in(&picture, [35, 36, 40]);
        if card.width != 360 {
            squeezed.push((width, card.width));
        }
    }
    assert_eq!(squeezed, []);
    let picture = bench.picture(WIDE).await;
    let card = card_in(&picture, [35, 36, 40]);
    assert_eq!((card.x + card.width, card.width), (1280 - 28, 360));
    // The fields end before it
    let ground = picture.get_pixel(card.x - 1, card.y);
    let mut between = (card.x - 26..card.x).flat_map(|x| (card.y..800).map(move |y| (x, y)));
    assert!(between.all(|(x, y)| picture.get_pixel(x, y) == ground));
}

/// The forms of `rml discord` come from its arguments.
#[tokio::test(flavor = "multi_thread")]
async fn the_commands_have_forms() {
    let mut bench = opened(r#"{ "mode": "dark" }"#, &json!({})).await;
    let commands = Route::Section(Section::Commands);
    bench.run(Message::Go(commands)).await;
    for name in [
        "enable", "disable", "show", "preview", "edit", "set", "unset",
    ] {
        let form = CommandForm::of(&format!("discord {name}"));
        assert!(form.is_some(), "{name}");
        let choose = CommandsMessage::Choose(format!("discord {name}"));
        let choose = pages::Message::Commands(choose);
        bench.run(Message::Page(choose)).await;
        let picture = bench.picture(WIDE).await;
        super::save(&picture, &format!("commands-discord-{name}"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_part_of_the_settings_is_drawn() {
    let tall = Size::new(1280.0, 1300.0);
    let small = Size::new(960.0, 1300.0);
    let mut bench = opened(r#"{ "mode": "dark" }"#, &json!({})).await;
    let settings = Route::Section(Section::Settings);
    bench.run(Message::Go(settings)).await;
    let off = bench.picture(tall).await;
    super::save(&off, "settings-tall");
    let reasons = ["Discord is not running"];
    let draft = Draft::of(json!({"enabled": true}));
    bench.app.pages.settings_discord().know(draft, &reasons);
    for size in [tall, small] {
        let on = bench.picture(size).await;
        super::save(&on, "settings-discord");
        assert!(on != off);
    }
}
