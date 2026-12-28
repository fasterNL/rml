use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rmlib::core::run::ServerAddress;
use rmlib::extra::instances::{Loader, PlayEvent};
use rmlib::extra::resman::servers::Servers;
use serde_json::{Value, json};

use super::card::{Action, Card, Facts, card, card_of};
use super::game::Played;
use super::settings::{Change, Field, Key, Settings, State, make};
use super::turn::read_since;
use super::{drawing, links, names, template};

fn address(text: &str) -> ServerAddress {
    text.parse().unwrap()
}

fn with(changes: &[Change]) -> Settings {
    let mut stored = json!({});
    make(&mut stored, &Change::Switch(None, true));
    for change in changes {
        make(&mut stored, change);
    }
    let settings = Settings::of(&stored);
    assert!(settings.problems.is_empty(), "{:?}", settings.problems);
    settings
}

fn off(state: State) -> Change {
    Change::Switch(Some(state), false)
}

fn field(state: State, field: Field, words: &[&str]) -> Change {
    Change::field(state, field, words).unwrap()
}

fn hide(key: Key) -> Change {
    Change::key(key, "true").unwrap()
}

fn lines(card: &Card) -> [&str; 2] {
    let [one, two] = &card.lines;
    [one.as_deref().unwrap_or("-"), two.as_deref().unwrap_or("-")]
}

fn sent(card: Card) -> String {
    format!("{:?}", card.activity())
}

#[test]
fn an_absent_value_takes_what_is_around_it_along() {
    let value = |name: &str| match name {
        "a" => Some("A".to_string()),
        "b" => Some("B (x), {a}".to_string()),
        _ => None,
    };
    for (line, wanted) in [
        ("{a}, {b}", Some("A, B (x), {a}")),
        ("{a}, {none}", Some("A")),
        ("{none}, {a}", Some("A")),
        ("{a}, {none}, {a}", Some("A, A")),
        ("{a} ({none} of {none})", Some("A")),
        ("{a} ({none}) and {a}", Some("A and A")),
        ("{a} (with [{none}] here)", Some("A")),
        ("{a}: \"{none}\"", Some("A")),
        ("In {none}", None),
        ("({none})", None),
        ("{none}", None),
        ("plain, text ()", Some("plain, text ()")),
        ("{a} - {none}", Some("A")),
        ("50% {} {a b} {a", Some("50% {} {a b} {a")),
    ] {
        assert_eq!(template::fill(line, value).as_deref(), wanted, "{line}");
    }
}

#[test]
fn a_value_of_another_state_is_refused() {
    let refused = |line: &str, state| template::check(line, state).unwrap_err();
    for (line, state, wanted) in [
        (
            "{server}",
            State::Singleplayer,
            "{server} is only for multiplayer",
        ),
        (
            "{server_name}",
            State::Singleplayer,
            "{server_name} is only for multiplayer",
        ),
        (
            "{action}",
            State::Launcher,
            "{action} is only for singleplayer and multiplayer",
        ),
        (
            "{biome}",
            State::Launcher,
            "there is no {biome}; launcher has {account}",
        ),
    ] {
        assert_eq!(refused(line, state), wanted);
    }
    for state in State::ALL {
        for (name, _, states) in template::VARIABLES {
            let fine = template::check(&format!("{{{name}}}"), state).is_ok();
            assert_eq!(fine, states.contains(&state), "{name} in {state}");
        }
    }
}

#[test]
fn the_default_cards() {
    let settings = with(&[]);
    let shown = |state| card(&settings, state, &Facts::example()).unwrap();
    let instance = "Fabulously Optimized, 26.2";
    for (state, wanted, pictures, buttons) in [
        (
            State::Launcher,
            ["In the launcher", "Not playing yet :3"],
            ["launcher", "-"],
            &["Get RML"][..],
        ),
        (
            State::Install,
            ["Installing Fabulously Optimized", "Assets: 64%"],
            ["cover", "launcher"],
            &["Get RML", "Get modpack"],
        ),
        (
            State::Singleplayer,
            [instance, "World \"Valley\""],
            ["cover", "player"],
            &["Get RML", "Get modpack"],
        ),
        (
            State::Multiplayer,
            [instance, "play.example.org (3 of 20)"],
            ["server", "player"],
            &["Get modpack", "Join Server"],
        ),
    ] {
        let card = shown(state);
        assert_eq!(lines(&card), wanted);
        let names = [&card.large, &card.small];
        let names = names.map(|shown| shown.as_ref().map_or("-", |shown| &shown.name));
        assert_eq!(names, pictures);
        let texts: Vec<&str> = card.buttons.iter().map(|b| b.0.as_str()).collect();
        assert_eq!(texts, buttons);
        assert!(card.time, "{state}");
    }
}

#[test]
fn without_a_modpack_or_an_answer_the_card_does_without() {
    let facts = Facts {
        instance: String::new(),
        loader: None,
        pack: None,
        players: None,
        world: None,
        ..Facts::example()
    };
    let settings = with(&[
        field(State::Multiplayer, Field::Line1, &["{instance}, {loader}"]),
        field(State::Singleplayer, Field::Small, &["cover"]),
        field(State::Singleplayer, Field::Button2, &["modpack"]),
    ]);
    let server = card(&settings, State::Multiplayer, &facts).unwrap();
    assert_eq!(lines(&server), ["Minecraft", "play.example.org"]);
    assert_eq!(server.buttons[0].0, "Get RML");
    let own = card(&settings, State::Singleplayer, &facts).unwrap();
    assert_eq!(lines(&own), ["Minecraft, 26.2", "Playing"]);
    assert_eq!(own.large.as_ref().unwrap().name, "minecraft");
    assert_eq!(own.small, None);
    assert_eq!(own.buttons.len(), 1, "{:?}", own.buttons);
}

#[test]
fn what_the_game_does_takes_the_second_line() {
    let second = |settings: &Settings, state, action| {
        let facts = Facts {
            action,
            ..Facts::example()
        };
        lines(&card(settings, state, &facts).unwrap())[1].to_string()
    };
    let own = State::Singleplayer;
    let settings = with(&[]);
    for (state, action, wanted) in [
        (own, Action::Loading, "Loading"),
        (own, Action::Menu, "In the menu"),
        (own, Action::Away, "Away"),
        (own, Action::TabbedOut, "World \"Valley\""),
        (State::Launcher, Action::Away, "Away"),
        (State::Install, Action::Away, "Assets: 64%"),
    ] {
        assert_eq!(second(&settings, state, action), wanted);
    }
    let settings = with(&[field(own, Field::Line2, &["{action} in {world}"])]);
    let wanted = "Tabbed out in Valley";
    assert_eq!(second(&settings, own, Action::TabbedOut), wanted);
    let settings = with(&[field(own, Field::Line2, &["none"])]);
    assert_eq!(second(&settings, own, Action::Loading), "-");
}

#[test]
fn the_next_state_that_is_on_takes_the_place_of_one_that_is_off() {
    use State::{Install, Launcher, Multiplayer, Singleplayer};
    let marked: Vec<Change> = State::ALL
        .into_iter()
        .map(|state| field(state, Field::Line1, &[state.name()]))
        .collect();
    // What is shown for the launcher, an installation, a world and a server
    let cases: [(&[State], [&str; 4]); 8] = [
        (&[], ["launcher", "install", "singleplayer", "multiplayer"]),
        (
            &[Multiplayer],
            ["launcher", "install", "singleplayer", "singleplayer"],
        ),
        (
            &[Singleplayer],
            ["launcher", "install", "launcher", "multiplayer"],
        ),
        (
            &[Singleplayer, Multiplayer],
            ["launcher", "install", "launcher", "launcher"],
        ),
        (
            &[Install],
            ["launcher", "launcher", "singleplayer", "multiplayer"],
        ),
        (&[Launcher], ["-", "install", "singleplayer", "multiplayer"]),
        (
            &[Launcher, Install],
            ["-", "-", "singleplayer", "multiplayer"],
        ),
        (
            &[Launcher, Singleplayer, Multiplayer],
            ["-", "install", "-", "-"],
        ),
    ];
    for (without, wanted) in cases {
        let mut changes = marked.clone();
        changes.extend(without.iter().map(|state| off(*state)));
        let settings = with(&changes);
        for (state, wanted) in State::ALL.into_iter().zip(wanted) {
            let shown = card(&settings, state, &Facts::example());
            let shown = shown.map_or("-".into(), |card| lines(&card)[0].to_string());
            assert_eq!(shown, wanted, "{state} without {without:?}");
            let own = card_of(&settings, state, &Facts::example());
            assert_eq!(lines(&own)[0], state.name());
        }
        // The game loads and has its menu in `singleplayer`
        for action in [Action::Loading, Action::Menu] {
            let facts = Facts {
                action,
                ..Facts::example()
            };
            let shown = card(&settings, Singleplayer, &facts);
            let shown = shown.map_or("-".into(), |card| lines(&card)[0].to_string());
            assert_eq!(shown, wanted[2]);
        }
    }
    let mut stored = json!({});
    make(&mut stored, &Change::Switch(None, false));
    let settings = Settings::of(&stored);
    for state in State::ALL {
        assert_eq!(card(&settings, state, &Facts::example()), None);
    }
}

#[test]
fn a_card_that_takes_the_place_is_whole() {
    let settings = with(&[
        off(State::Multiplayer),
        field(State::Singleplayer, Field::Time, &["false"]),
        field(State::Singleplayer, Field::Large, &["server"]),
        field(State::Singleplayer, Field::Button2, &["join"]),
    ]);
    let facts = Facts {
        since: Some(UNIX_EPOCH + Duration::from_secs(1000)),
        action: Action::Playing,
        ..Facts::example()
    };
    let shown = card(&settings, State::Multiplayer, &facts).unwrap();
    assert_eq!(lines(&shown)[1], "World \"Example\"");
    assert_eq!(shown.large.as_ref().unwrap().name, "launcher");
    assert_eq!(shown.buttons.len(), 1);
    assert!(!shown.time);
    assert_eq!(shown.activity().since, None);
    let settings = with(&[off(State::Multiplayer), off(State::Singleplayer)]);
    let shown = card(&settings, State::Multiplayer, &facts).unwrap();
    assert_eq!(lines(&shown), ["In the launcher", "Not playing yet :3"]);
    assert_eq!(shown.activity().since, facts.since);
}

/// A state with everything that could tell a secret.
fn telling(state: State) -> Vec<Change> {
    let line = match state {
        State::Multiplayer => "{server} {server_name} {account}",
        State::Singleplayer => "{world} {account}",
        _ => "{account}",
    };
    let link = format!("https://example.org/{}", line.replace(' ', "/"));
    vec![
        field(state, Field::Line1, &[line]),
        field(state, Field::Line2, &[line]),
        field(state, Field::Large, &["server"]),
        field(state, Field::Small, &["player"]),
        field(state, Field::Button1, &["join"]),
        field(state, Field::Button2, &[line, &link]),
    ]
}

fn secrets() -> Facts {
    Facts {
        account: "SecretNick".into(),
        world: Some("SecretWorld".into()),
        server: Some(address("secret.example.net:4242")),
        server_name: None,
        profile: Some(987_654),
        ..Facts::example()
    }
}

#[test]
fn a_hidden_address_goes_nowhere() {
    let (on_server, own) = (State::Multiplayer, State::Singleplayer);
    let mut told = 0;
    for replaced in [vec![], vec![off(on_server)], vec![off(on_server), off(own)]] {
        let mut changes: Vec<Change> = State::ALL.into_iter().flat_map(telling).collect();
        changes.extend(replaced);
        let shown = card(&with(&changes), on_server, &secrets()).unwrap();
        told += usize::from(sent(shown).contains("secret.example.net"));
        changes.push(hide(Key::HideAddress));
        let shown = sent(card(&with(&changes), on_server, &secrets()).unwrap());
        assert!(!shown.contains("secret.example"), "{shown}");
        assert!(!shown.contains("4242"), "{shown}");
    }
    // A world is called by the name of the server, and the launcher has nothing to tell
    assert_eq!(told, 1);
    let hidden = with(&[hide(Key::HideAddress)]);
    let shown = card(&hidden, on_server, &secrets()).unwrap();
    assert_eq!(lines(&shown)[1], "hidden server (3 of 20)");
    assert_eq!(shown.large.unwrap().name, "launcher");
    let texts: Vec<&str> = shown.buttons.iter().map(|b| b.0.as_str()).collect();
    assert_eq!(texts, ["Get modpack"]);
}

#[test]
fn a_hidden_world_goes_nowhere() {
    let mut changes = telling(State::Singleplayer);
    let shown = sent(card(&with(&changes), State::Singleplayer, &secrets()).unwrap());
    assert!(shown.contains("SecretWorld"), "{shown}");
    changes.push(hide(Key::HideWorld));
    let shown = sent(card(&with(&changes), State::Singleplayer, &secrets()).unwrap());
    assert!(!shown.contains("SecretWorld"), "{shown}");
    assert!(shown.contains("Hidden world"), "{shown}");
}

#[test]
fn a_server_is_the_world_of_the_card_that_takes_its_place() {
    let line = |hidden: &[Key], name: Option<&str>| {
        let mut changes = vec![off(State::Multiplayer)];
        changes.extend(hidden.iter().map(|key| hide(*key)));
        let facts = Facts {
            server_name: name.map(str::to_string),
            ..secrets()
        };
        let shown = card(&with(&changes), State::Multiplayer, &facts).unwrap();
        lines(&shown)[1].to_string()
    };
    let (address, world) = (Key::HideAddress, Key::HideWorld);
    let (named, telling) = (Some("My server"), Some("On Secret.example.net"));
    for (hidden, name, wanted) in [
        (&[][..], named, "World \"My server\""),
        (&[], None, "World \"Minecraft Server\""),
        (&[address], None, "World \"Minecraft Server\""),
        (&[address], named, "World \"My server\""),
        (&[], telling, "World \"On Secret.example.net\""),
        (&[address], telling, "World \"Minecraft Server\""),
        (&[world], named, "World \"Hidden world\""),
        (&[world], None, "World \"Hidden world\""),
        (&[world, address], named, "World \"Hidden world\""),
    ] {
        assert_eq!(line(hidden, name), wanted, "{hidden:?} {name:?}");
    }
}

#[test]
fn a_hidden_nickname_goes_nowhere() {
    for state in State::ALL {
        let mut changes = telling(state);
        changes.push(field(state, Field::Button1, &["profile"]));
        let shown = sent(card(&with(&changes), state, &secrets()).unwrap());
        assert!(shown.contains("SecretNick"), "{shown}");
        assert!(shown.contains("https://ely.by/u987654"), "{shown}");
        changes.push(hide(Key::HideNick));
        let shown = sent(card(&with(&changes), state, &secrets()).unwrap());
        assert!(!shown.contains("SecretNick"), "{shown}");
        assert!(!shown.contains("987654"), "{shown}");
        assert!(shown.contains("player"), "{shown}");
    }
}

#[test]
fn the_port_is_told_only_at_this_computer() {
    for (given, wanted) in [
        ("localhost:25566", "localhost:25566"),
        ("LOCALHOST:25566", "LOCALHOST:25566"),
        ("127.0.0.1:4000", "127.0.0.1:4000"),
        ("[::1]:4000", "[::1]:4000"),
        ("localhost", "localhost"),
        ("play.example.org:4000", "play.example.org"),
        ("play.example.org", "play.example.org"),
        ("192.168.1.5:4000", "192.168.1.5"),
        ("[2606:4700::1]:4000", "2606:4700::1"),
        ("localhost.example.org:4000", "localhost.example.org"),
    ] {
        let facts = Facts {
            server: Some(address(given)),
            server_name: None,
            players: None,
            ..Facts::example()
        };
        let shown = card(&with(&[]), State::Multiplayer, &facts).unwrap();
        assert_eq!(lines(&shown)[1], wanted);
    }
}

#[test]
fn a_friend_gets_the_port_but_no_address_of_a_home() {
    let join = |text: &str| links::join(&address(text), "26.2");
    let page = "https://apponela.github.io/rml-landing/#address=";
    for (given, wanted) in [
        ("play.example.org", "play.example.org"),
        ("play.example.org:25565", "play.example.org"),
        ("play.example.org:4000", "play.example.org%3A4000"),
        ("8.8.8.8:4000", "8.8.8.8%3A4000"),
        ("172.32.0.1", "172.32.0.1"),
        ("[2606:4700::1]:4000", "%5B2606%3A4700%3A%3A1%5D%3A4000"),
    ] {
        let wanted = format!("{page}{wanted}&version=26.2");
        assert_eq!(join(given), Some(wanted));
        assert!(links::server_icon(&address(given)).is_some());
    }
    for home in [
        "localhost",
        "localhost:4000",
        "127.0.0.1",
        "127.1",
        "[::1]:4000",
        "192.168.1.5:4000",
        "10.0.0.1",
        "172.16.0.1",
        "172.31.9.9",
        "169.254.1.1",
        "100.64.0.1",
        "0.0.0.0",
        "fe80::1",
        "fc00::1",
        "fd12::1",
        "::ffff:192.168.1.5",
        "my-computer",
        "nas.local",
        "pc.lan.",
    ] {
        assert_eq!(join(home), None, "{home}");
        assert_eq!(links::server_icon(&address(home)), None, "{home}");
        let facts = Facts {
            server: Some(address(home)),
            ..Facts::example()
        };
        let shown = card(&with(&[]), State::Multiplayer, &facts).unwrap();
        assert_eq!(shown.large.as_ref().unwrap().name, "launcher");
        assert_eq!(shown.buttons.len(), 1);
        assert!(!sent(shown).contains("mcsrvstat"));
    }
    assert_eq!(links::encode("a\"<b>&ü"), "a%22%3Cb%3E%26%C3%BC");
}

#[test]
fn a_server_is_called_by_its_name_in_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let at = |server: &str| names::name_of(dir.path(), &address(server));
    let usual = "Minecraft Server";
    assert_eq!(at("play.example.org"), usual, "no list");
    let servers = Servers::at(dir.path());
    for (name, server) in [
        ("Friends", "Play.Example.org"),
        ("Other port", "play.example.org:4000"),
        ("Minecraft Server", "unnamed.example.org"),
        ("mc.address.org", "address.example.org"),
        ("§aGreen §lone", "colors.example.org"),
        ("§a", "empty.example.org"),
        ("Six", "2606:4700:0::1"),
    ] {
        servers.add(name, server).unwrap();
    }
    for (server, wanted) in [
        ("play.example.org", "Friends"),
        ("PLAY.example.org:25565", "Friends"),
        ("play.example.org:4000", "Other port"),
        ("play.example.org:4001", usual),
        ("unnamed.example.org", usual),
        ("address.example.org", "mc.address.org"),
        ("colors.example.org", "Green one"),
        ("empty.example.org", usual),
        ("[2606:4700::1]:25565", "Six"),
        ("unknown.example.org", usual),
    ] {
        assert_eq!(at(server), wanted, "{server}");
    }
    let whole = std::fs::read(servers.path()).unwrap();
    for broken in [&whole[..whole.len() / 2], b"\x0a\xff\xff", b""] {
        std::fs::write(servers.path(), broken).unwrap();
        assert_eq!(at("play.example.org"), usual, "{broken:?}");
        assert_eq!(std::fs::read(servers.path()).unwrap(), broken);
    }
}

#[test]
fn the_name_of_a_server_is_told_unless_it_tells_the_hidden_address() {
    let named = field(State::Multiplayer, Field::Line2, &["{server_name}"]);
    let line = |changes: &[Change], name: Option<&str>| {
        let facts = Facts {
            server_name: name.map(str::to_string),
            ..secrets()
        };
        let shown = card(&with(changes), State::Multiplayer, &facts).unwrap();
        lines(&shown)[1].to_string()
    };
    let shown = [named.clone()];
    let hidden = [named, hide(Key::HideAddress)];
    let usual = "Minecraft Server";
    for (name, while_hidden) in [
        ("Friends", "Friends"),
        ("Survival 1.21.4, v2", "Survival 1.21.4, v2"),
        (usual, usual),
        ("secret.example.net", usual),
        ("Fun on SECRET.example.net!", usual),
        ("(secret.example.net:4242)", usual),
        ("mc.other.org", usual),
        ("Join 93.184.215.14:25565", usual),
        ("localhost", usual),
    ] {
        assert_eq!(line(&shown, Some(name)), name);
        assert_eq!(line(&hidden, Some(name)), while_hidden, "{name}");
    }
    assert_eq!(line(&shown, None), usual);
    assert_eq!(line(&hidden, None), usual);
}

#[test]
fn one_state_switched_on_brings_the_activity_and_the_rest_is_remembered() {
    let mut stored = json!({});
    let mut switch = |state, on| {
        make(&mut stored, &Change::Switch(state, on));
        let settings = Settings::of(&stored);
        State::ALL.map(|state| settings.is_on(state))
    };
    let (yes, no) = (true, false);
    assert_eq!(switch(Some(State::Install), true), [no, yes, no, no]);
    assert_eq!(switch(Some(State::Launcher), true), [yes, yes, no, no]);
    assert_eq!(switch(None, false), [no; 4]);
    assert_eq!(switch(None, true), [yes, yes, no, no]);
    assert_eq!(switch(Some(State::Install), false), [yes, no, no, no]);
    // The last one takes the activity along, and comes back with it
    assert_eq!(switch(Some(State::Launcher), false), [no; 4]);
    assert_eq!(switch(None, true), [yes, no, no, no]);
    assert_eq!(switch(None, true), [yes; 4]);
    assert!(State::ALL.into_iter().all(|state| with(&[]).is_on(state)));
}

#[test]
fn what_cannot_be_used_is_refused() {
    use Field::{Button1, Large, Line1, Time};
    let long = "x".repeat(129);
    let link = format!("https://example.org/{}", "x".repeat(500));
    let picture = format!("https://example.org/{}", "x".repeat(250));
    for (of, words, wanted) in [
        (Line1, &[""][..], "cannot be empty"),
        (Line1, &["a\nb"], "line breaks"),
        (Line1, &[&long], "at most 128 characters, not 129"),
        (Line1, &["{server}"], "only for multiplayer"),
        (Large, &["biome"], "expected minecraft, launcher"),
        (Large, &["http://example.org/a.png"], "https://"),
        (Large, &[&picture], "256"),
        (Time, &["maybe"], "true or false"),
        (Button1, &["poke"], "expected modpack, join"),
        (Button1, &["Site", "http://example.org"], "https://"),
        (Button1, &["Site", "javascript:alert(1)"], "https://"),
        (Button1, &["Site", &link], "512"),
        (Button1, &[&long[..33], "rml"], "at most 32 characters"),
        (
            Button1,
            &["Site", "https://example.org/{server}"],
            "only for multiplayer",
        ),
    ] {
        let refused = Change::field(State::Singleplayer, of, words).unwrap_err();
        assert!(refused.contains(wanted), "{words:?}: {refused}");
        assert!(refused.starts_with("singleplayer "), "{refused}");
    }
    assert!(Change::key(Key::Idle, "1441").is_err());
    assert!(Change::key(Key::Idle, "-1").is_err());
    assert!(Change::key(Key::HideNick, "yes").is_err());
    assert!(Change::key(Key::Idle, "0").is_ok());
}

#[test]
fn a_file_edited_by_hand_does_no_harm() {
    let stored = json!({
        "enabled": "yes", "off": "launcher", "hide_address": 5, "idle": -3,
        "states": {
            "launcher": {"line1": ["x"], "line2": "None", "large": "biome", "time": 1},
            "singleplayer": {"line1": "{server}", "button1": {"text": "x"}, "button2": 4},
            "other": 1
        },
        "unknown": true
    });
    let settings = Settings::of(&stored);
    assert!(!settings.enabled);
    // Not shown because of a mistake
    assert!(settings.hide_address && !settings.hide_world);
    assert_eq!(settings.idle, 10);
    assert_eq!(settings.problems.len(), 8, "{:?}", settings.problems);
    let look = settings.look(State::Launcher);
    assert_eq!(look.line(Field::Line1), "In the launcher");
    assert_eq!(look.line(Field::Line2), "None");
    assert_eq!(look.own, [Field::Line2]);
    for stored in [json!([]), json!({"states": []}), Value::Null] {
        assert!(!Settings::of(&stored).enabled);
    }
    // And is mended where it is changed, keeping what is not ours
    let mut stored = json!({"states": 5, "unknown": true});
    make(&mut stored, &field(State::Launcher, Field::Line1, &["Hi"]));
    assert_eq!(stored["states"]["launcher"]["line1"], "Hi");
    assert_eq!(stored["unknown"], true);
    let back = Change::Field(State::Launcher, Field::Line1, None);
    make(&mut stored, &back);
    assert_eq!(Settings::of(&stored), Settings::default());
}

#[test]
fn links_of_buttons_have_encoded_values_or_no_button() {
    let link = "https://example.org/?w={world}";
    let words = ["See {world}", link];
    let settings = with(&[
        field(State::Singleplayer, Field::Button1, &words),
        field(State::Singleplayer, Field::Button2, &["none"]),
    ]);
    let button = |world: Option<&str>| {
        let facts = Facts {
            world: world.map(str::to_string),
            ..Facts::example()
        };
        let shown = card(&settings, State::Singleplayer, &facts).unwrap();
        shown.buttons.first().cloned()
    };
    let shown = button(Some("a&b=/ü")).unwrap();
    assert_eq!(shown.0, "See a&b=/ü");
    assert_eq!(shown.1, "https://example.org/?w=a%26b%3D%2F%C3%BC");
    assert_eq!(button(None), None);
}

#[test]
fn the_time_goes_on_through_every_state() {
    let since = UNIX_EPOCH + Duration::from_secs(1_000_000);
    let world =
        "[12:00:01] [Server thread/INFO]: Starting integrated minecraft server version 26.2";
    let server = "[12:00:02] [Render thread/INFO]: Connecting to play.example.org, 25565";
    let left = "[12:00:03] [Server thread/INFO]: Stopping server";
    let (install, own, on_server) = (State::Install, State::Singleplayer, State::Multiplayer);
    for without in [
        vec![],
        vec![off(install), off(on_server)],
        vec![off(install), off(own), off(on_server)],
    ] {
        let facts = Facts {
            since: Some(since),
            server: None,
            ..Facts::example()
        };
        let mut played = Played::new(with(&without), facts);
        let check = |played: &mut Played| {
            let shown = played.card().unwrap().activity();
            assert_eq!(shown.since, Some(since), "{shown:?}");
        };
        let version = "26.2".to_string();
        assert!(played.event(&PlayEvent::InstallingMinecraft { version }));
        check(&mut played);
        played.tracker.started();
        check(&mut played);
        for line in [world, left, server] {
            assert!(played.line(line), "{line}");
            check(&mut played);
        }
        assert_eq!(played.facts.server, Some(address("play.example.org:25565")));
        assert_eq!(played.facts.world, None);
        assert_eq!(played.facts.server_name, None);
    }
}

#[test]
fn a_beginning_that_makes_no_sense_is_not_taken_over() {
    let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let since = |text: &str| read_since(text, now);
    let before = |seconds| Some(now - Duration::from_secs(seconds));
    assert_eq!(since("1799999000"), before(1000));
    assert_eq!(since("1800000000"), before(0));
    for text in [
        "1800000001",
        "18446744073709551615",
        "0",
        "1700000000",
        "-5",
        "",
        "now",
        "1799999000.5",
        " 1799999000",
    ] {
        assert_eq!(since(text), None::<SystemTime>, "{text}");
    }
}

#[test]
fn every_loader_has_its_picture() {
    let settings = with(&[field(State::Singleplayer, Field::Large, &["loader"])]);
    let shown = |loader| {
        let facts = Facts {
            loader,
            ..Facts::example()
        };
        sent(card(&settings, State::Singleplayer, &facts).unwrap())
    };
    for loader in Loader::ALL {
        let picture = format!("image: \"{}\"", loader.id());
        assert!(shown(Some(loader)).contains(&picture), "{loader}");
    }
    assert!(shown(None).contains("image: \"minecraft\""));
}

#[test]
fn a_snapshot_has_a_picture_of_its_own() {
    let facts = Facts {
        version: "26.4.1-rc-4".into(),
        snapshot: true,
        loader: None,
        pack: None,
        ..Facts::example()
    };
    // The last two are not there, and `minecraft` takes their place
    for picture in ["minecraft", "cover", "loader"] {
        let settings = with(&[field(State::Singleplayer, Field::Large, &[picture])]);
        let shown = sent(card(&settings, State::Singleplayer, &facts).unwrap());
        assert!(
            shown.contains("image: \"minecraft-snapshot\""),
            "{picture}: {shown}"
        );
    }
}

#[test]
fn the_drawing_has_everything_on_the_card() {
    let shown = card_of(&with(&[]), State::Multiplayer, &Facts::example());
    let drawn = drawing::draw(&shown, true);
    let wanted = [
        "          Playing rml",
        "[server]  Fabulously Optimized, 26.2",
        "(player)  play.example.org (3 of 20)",
        "          12:34 elapsed",
        "[ Get modpack ]  https://modrinth.com/modpack/fabulously-optimized",
        "[ Join Server ]  https://apponela.github.io/rml-landing/#address=play.example.org&version=26.2",
    ];
    assert_eq!(drawn, wanted);
}
