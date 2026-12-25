use rmlib::extra::server::ServerState;

use super::super::ui::Colors;
use super::draw::{frame, text};
use super::*;

pub(super) fn row(name: &str, state: ServerState) -> HostRow {
    let properties = [
        ("server-ip", "127.0.0.1"),
        ("server-port", "25565"),
        ("online-mode", "true"),
        ("motd", "A server"),
    ];
    HostRow {
        name: name.into(),
        version: "1.21.1".into(),
        state,
        address: "localhost".into(),
        port: 25565,
        eula: true,
        properties: properties.map(|(k, v)| (k.into(), v.into())).to_vec(),
        ..HostRow::default()
    }
}

fn reply(app: &mut App, reply: HostReply) -> Vec<Effect> {
    app.on_reply(Reply::Host(reply))
}

/// On the Hosting screen with these servers and the output of the first.
fn hosting(rows: Vec<HostRow>, lines: &[&str]) -> App {
    let mut app = app();
    press(&mut app, KeyCode::Char('9'));
    let active = rows.first().is_some_and(HostRow::active);
    let name = rows.first().map(|r| r.name.clone()).unwrap_or_default();
    reply(&mut app, HostReply::List(Ok(rows)));
    let lines: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let read = if active {
        ConsoleRead::Live(lines, 2)
    } else {
        ConsoleRead::File(Some((lines, None)))
    };
    reply(&mut app, HostReply::Console(name, 0, Ok(read)));
    app
}

fn running() -> App {
    let mut my = row("my", ServerState::Running);
    my.players = vec!["Steve".into()];
    let rows = vec![my, row("old", ServerState::Stopped)];
    hosting(rows, &["[Server]: Done (1s)!", "[Server]: Steve joined"])
}

/// The action the key asks for, or nothing.
fn asked(effects: &[Effect]) -> Option<(&str, HostAction)> {
    match effects {
        [Effect::Host(HostEffect::Run(name, action))] => Some((name, *action)),
        _ => None,
    }
}

fn words(effects: &[Effect]) -> Vec<String> {
    let [Effect::Exec(invocation)] = effects else {
        panic!("{effects:?}");
    };
    let args = invocation.args.iter();
    args.map(|a| a.to_string_lossy().into_owned()).collect()
}

pub(super) fn states() -> Vec<(&'static str, App)> {
    let empty = hosting(Vec::new(), &[]);
    let mut crashed = row("my", ServerState::Crashed);
    crashed.exit = Some("exit code 1".into());
    let mut settings = running();
    settings.hosting.list.select(1);
    press(&mut settings, KeyCode::Char('l'));
    press(&mut settings, KeyCode::Char('l'));
    let mut players = running();
    press(&mut players, KeyCode::Char('l'));
    let mut typing = running();
    press(&mut typing, KeyCode::Enter);
    typed(&mut typing, "say 漢字");
    let mut editing = running();
    press(&mut editing, KeyCode::Char('h'));
    press(&mut editing, KeyCode::Enter);
    press(&mut editing, KeyCode::Enter);
    let mut badge = running();
    press(&mut badge, KeyCode::Char('1'));
    vec![
        ("no servers", empty),
        ("running server", running()),
        ("command line", typing),
        (
            "stopped server",
            hosting(vec![row("my", ServerState::Stopped)], &["bye"]),
        ),
        (
            "crashed server",
            hosting(vec![crashed], &[&"long ".repeat(80)]),
        ),
        ("server settings", settings),
        ("server setting", editing),
        ("players", players),
        ("server badge", badge),
    ]
}

#[test]
fn hosting_is_drawn_at_80_columns() {
    let mut app = running();
    let shown = text(&mut app, 80, 24);
    for wanted in [
        "9 Host",
        "8 CLI",
        "my",
        "1.21.1",
        "running",
        "stopped",
        "Steve",
        "Done (1s)!",
        "s start/stop",
        "Enter types a command",
    ] {
        assert!(shown.contains(wanted), "{wanted}\n{shown}");
    }
    let mut open = row("my", ServerState::Stopped);
    open.open = true;
    let mut open = hosting(vec![open], &[]);
    press(&mut open, KeyCode::Char('h'));
    assert!(text(&mut open, 80, 24).contains("Online mode is off"));
    let mut empty = hosting(Vec::new(), &[]);
    assert!(text(&mut empty, 80, 24).contains("n makes one"));
    let mut badge = running();
    press(&mut badge, KeyCode::Char('1'));
    let shown = text(&mut badge, 80, 24);
    let header = shown.lines().nth(1).unwrap();
    assert!(
        header.contains("fun") && header.contains("server my"),
        "{shown}"
    );
    for (name, mut app) in states() {
        // Narrow terminals too
        for width in [30, 60, 80, 140] {
            frame(&mut app, width, 24, Colors::True);
        }
        if name == "server settings" {
            let shown = text(&mut app, 80, 24);
            assert!(shown.contains("Memory") && shown.contains("4G"), "{shown}");
        }
    }
}

#[test]
fn output_from_a_server_is_drawn_without_control_sequences() {
    // What the task does with what the server wrote
    let lines = super::super::text::clean_lines("\u{1b}[2J\u{1b}]0;title\u{7}plain\u{9b}31m");
    assert_eq!(lines, ["plain"]);
}

#[test]
fn nine_opens_the_servers_and_the_list_is_asked_once_at_a_time() {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('9'));
    assert!(matches!(effects[..], [Effect::Host(HostEffect::List)]));
    // No second question while the first has no answer
    for _ in 0..20 {
        assert!(app.tick().is_empty());
    }
    let rows = vec![row("my", ServerState::Running)];
    let effects = reply(&mut app, HostReply::List(Ok(rows)));
    let [Effect::Host(HostEffect::Console(name, 0, None))] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(name, "my");
    let effects = app.tick();
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::Host(HostEffect::Console(..))))
    );
}

#[test]
fn letters_typed_into_the_command_line_are_not_shortcuts() {
    let mut app = running();
    press(&mut app, KeyCode::Enter);
    assert!(app.typing());
    typed(&mut app, "srpdqnm 9?!C/");
    assert_eq!(app.hosting.input.text(), "srpdqnm 9?!C/");
    assert!(app.screen == Screen::Hosting && matches!(app.overlay, Overlay::None));
    let effects = press(&mut app, KeyCode::Enter);
    let [Effect::Host(HostEffect::Send(name, command))] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!((name.as_str(), command.as_str()), ("my", "srpdqnm 9?!C/"));
    typed(&mut app, "list");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Up);
    assert_eq!(app.hosting.input.text(), "list");
    press(&mut app, KeyCode::Up);
    assert_eq!(app.hosting.input.text(), "srpdqnm 9?!C/");
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    assert_eq!(app.hosting.input.text(), "");
    press(&mut app, KeyCode::Esc);
    assert!(!app.typing());
    // The server stopped: nothing to type into
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert!(!app.typing());
}

#[test]
fn keys_start_stop_and_ask_before_what_loses_something() {
    let mut app = running();
    assert_eq!(app.running_servers(), ["my"]);
    let effects = press(&mut app, KeyCode::Char('s'));
    assert_eq!(asked(&effects), Some(("my", HostAction::Stop)));
    assert!(
        press(&mut app, KeyCode::Char('r')).is_empty(),
        "one at a time"
    );
    // It did not stop: force is offered, and refused by default
    let failed = Err(vec!["did not stop".into()]);
    let done = HostReply::Done("my".into(), HostAction::Stop, failed);
    reply(&mut app, done);
    assert!(matches!(app.overlay, Overlay::Confirm { .. }));
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    let effects = press(&mut app, KeyCode::Char('y'));
    assert_eq!(asked(&effects), Some(("my", HostAction::Kill)));

    press(&mut app, KeyCode::Char('d'));
    assert!(app.status.error && matches!(app.overlay, Overlay::None));
    press(&mut app, KeyCode::Down);
    assert!(press(&mut app, KeyCode::Char('d')).is_empty());
    let effects = press(&mut app, KeyCode::Char('y'));
    assert!(
        matches!(&effects[..], [Effect::Host(HostEffect::Delete(name))] if name == "old"),
        "{effects:?}"
    );
}

#[test]
fn the_eula_is_accepted_by_a_yes_only() {
    let mut new = row("new", ServerState::Stopped);
    new.eula = false;
    let mut app = hosting(vec![new], &[]);
    assert!(press(&mut app, KeyCode::Char('s')).is_empty());
    assert!(text(&mut app, 80, 24).contains("https://aka.ms/MinecraftEULA"));
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('s'));
    let effects = press(&mut app, KeyCode::Char('y'));
    let start = HostAction::Start { accept_eula: true };
    assert_eq!(asked(&effects), Some(("new", start)));
    assert_eq!(
        start.args("new"),
        ["server", "start", "--accept-eula", "--", "new"]
    );
}

#[test]
fn p_joins_and_asks_about_another_version() {
    let mut app = running();
    let effects = press(&mut app, KeyCode::Char('p'));
    let [Effect::Terminal(invocation, _)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert!(invocation.shown.contains("--server=localhost:25565"));

    let mut other = row("my", ServerState::Running);
    other.version = "1.20.4".into();
    other.address = "0.0.0.0".into();
    let mut app = hosting(vec![other], &[]);
    assert!(press(&mut app, KeyCode::Char('p')).is_empty());
    assert!(matches!(app.overlay, Overlay::Confirm { .. }));
    let effects = press(&mut app, KeyCode::Char('y'));
    let [Effect::Terminal(invocation, _)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert!(invocation.shown.contains("--server=localhost:25565"));
}

#[test]
fn settings_are_changed_through_server_edit() {
    let mut app = running();
    press(&mut app, KeyCode::Char('h'));
    press(&mut app, KeyCode::Enter);
    // Port
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Backspace);
    press(&mut app, KeyCode::Char('6'));
    let effects = press(&mut app, KeyCode::Enter);
    assert_eq!(
        words(&effects),
        ["server", "edit", "--port=25566", "--", "my"]
    );

    let mut app = running();
    press(&mut app, KeyCode::Char('h'));
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Enter);
    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    let effects = press(&mut app, KeyCode::Enter);
    assert_eq!(
        words(&effects),
        ["server", "edit", "--set=motd=", "--", "my"]
    );
}

#[test]
fn server_forms_take_the_selected_server() {
    let mut app = running();
    press(&mut app, KeyCode::Char('m'));
    press(&mut app, KeyCode::Enter);
    let Overlay::Form(form) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    assert_eq!(form.spec.title(), "server edit");
    assert_eq!(form.value("name").as_deref(), Some("my"));
}

#[test]
fn a_console_follows_is_searched_and_starts_anew() {
    let mut app = running();
    typed(&mut app, "/done");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.hosting.console.found, Some(0));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::End);
    let more = |app: &mut App, after, next, line: &str| {
        let read = ConsoleRead::Live(vec![line.into()], next);
        reply(app, HostReply::Console("my".into(), after, Ok(read)));
    };
    more(&mut app, 2, 3, "more");
    assert_eq!(app.hosting.console.lines.len(), 3);
    // Started again: its lines are counted from the start
    more(&mut app, 3, 1, "anew");
    assert_eq!(app.hosting.console.lines, ["anew"]);
    // An answer to an older question changes nothing
    more(&mut app, 3, 9, "stale");
    assert_eq!(app.hosting.console.lines, ["anew"]);
}
