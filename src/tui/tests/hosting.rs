use rmlib::extra::server::ServerState;

use rmlib::extra::server::{PlayerAction, PlayerList, ServerContent, ServerCore};

use super::super::form::Form;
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

fn found(name: &str) -> HostRow {
    HostRow {
        name: name.into(),
        version: "b1.7.3".into(),
        found: Some(vec!["beta.jar".into()]),
        ..HostRow::default()
    }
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
    press(&mut editing, KeyCode::Char('h'));
    press(&mut editing, KeyCode::Enter);
    press(&mut editing, KeyCode::Enter);
    let mut badge = running();
    press(&mut badge, KeyCode::Char('1'));
    let mut lists = running();
    lists.hosting.players.set(vec![player(None, "Steve")]);
    press(&mut lists, KeyCode::Char('l'));
    press(&mut lists, KeyCode::Enter);
    press(&mut lists, KeyCode::Enter);
    let world = world(ServerState::Stopped);
    vec![
        ("server plugins", with_plugins()),
        ("player menu", lists),
        ("world", world),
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
        ("server icon", choosing_an_icon(&["grass", "unknown"])),
        ("no icons", choosing_an_icon(&[])),
        ("server cores", on_setting(paper(), "core").0),
        ("server builds", choosing_a_build(40)),
        ("no builds", choosing_a_build(0)),
        ("server setting", editing),
        ("players", players),
        ("server badge", badge),
        ("not set up", hosting(vec![found("beta 1.7.3")], &[])),
    ]
}

fn player(list: Option<PlayerList>, name: &str) -> PlayerRow {
    PlayerRow {
        list,
        name: name.into(),
        note: String::new(),
    }
}

/// On the World tab with a backup and a data pack.
fn world(state: ServerState) -> App {
    let lines: &[&str] = &[];
    let mut app = hosting(vec![row("my", state)], lines);
    let effects = press(&mut app, KeyCode::Char('h'));
    let asked = effects
        .iter()
        .any(|e| matches!(e, Effect::Host(HostEffect::World(name)) if name == "my"));
    assert!(asked, "{effects:?}");
    let rows = vec![
        WorldRow {
            pack: None,
            name: "20260101-120000".into(),
            note: "manual".into(),
        },
        WorldRow {
            pack: Some(true),
            name: "vein.zip".into(),
            note: String::new(),
        },
    ];
    reply(&mut app, HostReply::World("my".into(), Ok(rows)));
    app
}

fn host_effect(effects: &[Effect]) -> &HostEffect {
    match effects {
        [Effect::Host(effect)] => effect,
        _ => panic!("{effects:?}"),
    }
}

#[test]
fn players_are_added_and_removed_from_their_tab() {
    let mut my = row("my", ServerState::Running);
    my.players = vec!["Steve".into()];
    my.listed = vec![(PlayerList::Ops, "Alex".into(), "level 4".into())];
    let mut app = hosting(vec![my.clone()], &[]);
    press(&mut app, KeyCode::Char('l'));
    let shown = text(&mut app, 80, 24);
    for wanted in ["Online", "Operators", "Alex", "level 4"] {
        assert!(shown.contains(wanted), "{wanted}\n{shown}");
    }
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Enter);
    // Kick, then ban: the second is asked about
    press(&mut app, KeyCode::Down);
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert!(matches!(app.overlay, Overlay::Confirm { .. }));
    let effects = press(&mut app, KeyCode::Char('y'));
    assert!(matches!(
        host_effect(&effects),
        HostEffect::Player(_, PlayerAction::Ban, Some(who)) if who == "Steve"
    ));

    let mut app = hosting(vec![my.clone()], &[]);
    press(&mut app, KeyCode::Char('l'));
    press(&mut app, KeyCode::Char('a'));
    press(&mut app, KeyCode::Enter);
    typed(&mut app, "Kai");
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(
        host_effect(&effects),
        HostEffect::Player(_, PlayerAction::WhitelistAdd, Some(who)) if who == "Kai"
    ));

    // Stopped: entries can only be removed
    my.state = ServerState::Stopped;
    my.players.clear();
    let mut app = hosting(vec![my], &[]);
    press(&mut app, KeyCode::Char('l'));
    assert!(press(&mut app, KeyCode::Char('a')).is_empty());
    assert!(matches!(app.overlay, Overlay::None));
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Enter);
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(
        host_effect(&effects),
        HostEffect::Player(_, PlayerAction::Deop, Some(who)) if who == "Alex"
    ));
}

#[test]
fn the_world_tab_backs_up_restores_and_changes_packs() {
    let mut app = world(ServerState::Stopped);
    let effects = press(&mut app, KeyCode::Char('b'));
    assert_eq!(words(&effects), ["server", "backup", "--", "my"]);

    let mut app = world(ServerState::Stopped);
    press(&mut app, KeyCode::Enter);
    assert!(press(&mut app, KeyCode::Char('r')).is_empty());
    let effects = press(&mut app, KeyCode::Char('y'));
    assert_eq!(
        words(&effects),
        ["server", "restore", "--yes", "--", "my", "20260101-120000"]
    );

    let mut app = world(ServerState::Stopped);
    press(&mut app, KeyCode::Enter);
    // Not the server while inside the list
    assert!(press(&mut app, KeyCode::Char('d')).is_empty());
    assert!(matches!(app.overlay, Overlay::None));
    press(&mut app, KeyCode::Down);
    assert!(press(&mut app, KeyCode::Char('r')).is_empty());
    let effects = press(&mut app, KeyCode::Char(' '));
    assert!(matches!(
        host_effect(&effects),
        HostEffect::Datapack(_, pack, Some(false)) if pack == "vein.zip"
    ));
    let mut app = world(ServerState::Stopped);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Down);
    assert!(press(&mut app, KeyCode::Char('d')).is_empty());
    let effects = press(&mut app, KeyCode::Char('y'));
    assert!(matches!(
        host_effect(&effects),
        HostEffect::Datapack(_, _, None)
    ));

    // A running one: `r` restarts, inside the list it refuses to restore
    let mut app = world(ServerState::Running);
    let effects = press(&mut app, KeyCode::Char('r'));
    assert_eq!(asked(&effects), Some(("my", HostAction::Restart)));
    press(&mut app, KeyCode::Enter);
    assert!(press(&mut app, KeyCode::Char('r')).is_empty());
    assert!(app.status.error);
}

#[test]
fn another_version_is_asked_about_and_a_step_back_is_said() {
    let mut app = hosting(vec![row("my", ServerState::Stopped)], &[]);
    press(&mut app, KeyCode::Char('h'));
    press(&mut app, KeyCode::Char('h'));
    press(&mut app, KeyCode::Enter);
    for _ in 0..3 {
        press(&mut app, KeyCode::Down);
    }
    press(&mut app, KeyCode::Enter);
    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    typed(&mut app, "1.20.4");
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(
        host_effect(&effects),
        HostEffect::CheckVersion(_, version) if version == "1.20.4"
    ));
    reply(
        &mut app,
        HostReply::Version("my".into(), "1.20.4".into(), Ok(true)),
    );
    assert!(text(&mut app, 80, 24).contains("damage the world"));
    let effects = press(&mut app, KeyCode::Char('y'));
    assert_eq!(
        words(&effects),
        [
            "server",
            "edit",
            "--version=1.20.4",
            "--allow-downgrade",
            "--",
            "my"
        ]
    );
}

#[test]
fn a_password_is_neither_shown_nor_an_argument() {
    let mut my = row("my", ServerState::Stopped);
    my.properties = vec![("rcon.password".into(), "••••".into())];
    let mut app = hosting(vec![my], &[]);
    press(&mut app, KeyCode::Char('h'));
    press(&mut app, KeyCode::Char('h'));
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Enter);
    typed(&mut app, "hunter2");
    assert!(!text(&mut app, 80, 24).contains("hunter2"));
    let effects = press(&mut app, KeyCode::Enter);
    let [Effect::Exec(command)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(command.stdin.as_deref(), Some("hunter2"));
    assert!(!command.shown.contains("hunter2"));
    assert!(
        !command
            .args
            .iter()
            .any(|a| a.to_string_lossy().contains("hunter2"))
    );
    assert!(!text(&mut app, 80, 24).contains("hunter2"));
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

/// On the settings of a server with `grass`, the list of icons open.
fn choosing_an_icon(names: &[&str]) -> App {
    let mut my = row("my", ServerState::Stopped);
    my.icon = Some("grass".into());
    let mut app = hosting(vec![my], &[]);
    press(&mut app, KeyCode::Char('l'));
    press(&mut app, KeyCode::Char('l'));
    press(&mut app, KeyCode::Enter);
    let lines = app.hosting.settings.all();
    let at = lines.iter().position(|r| r.key == "icon").unwrap();
    assert_eq!(lines[at].value, "grass");
    app.hosting.settings.select(at);
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(host_effect(&effects), HostEffect::Icons(name) if name == "my"));
    let names = names.iter().map(|n| n.to_string()).collect();
    reply(&mut app, HostReply::Icons("my".into(), Ok(names)));
    app
}

#[test]
fn the_icon_of_a_server_is_chosen_from_a_list() {
    // The stored one is selected: choosing it copies its file again
    let mut app = choosing_an_icon(&["chest", "grass"]);
    let effects = press(&mut app, KeyCode::Enter);
    let again = ["server", "edit", "--icon=grass", "--", "my"];
    assert_eq!(words(&effects), again);

    let mut app = choosing_an_icon(&["chest", "grass"]);
    press(&mut app, KeyCode::Up);
    let effects = press(&mut app, KeyCode::Enter);
    let chosen = ["server", "edit", "--icon=chest", "--", "my"];
    assert_eq!(words(&effects), chosen);

    let mut app = choosing_an_icon(&["chest", "grass"]);
    press(&mut app, KeyCode::Home);
    let effects = press(&mut app, KeyCode::Enter);
    let unset = ["server", "edit", "--unset=icon", "--", "my"];
    assert_eq!(words(&effects), unset);

    let mut app = choosing_an_icon(&[]);
    let shown = text(&mut app, 80, 24);
    assert!(shown.contains("rml init"), "{shown}");
}

fn paper() -> HostRow {
    let mut my = row("my", ServerState::Stopped);
    my.core = ServerCore::Paper;
    my.build = Some("133".into());
    my
}

/// After Enter on this line of the settings.
fn on_setting(server: HostRow, key: &str) -> (App, Vec<Effect>) {
    let mut app = hosting(vec![server], &[]);
    press(&mut app, KeyCode::Char('l'));
    press(&mut app, KeyCode::Char('l'));
    press(&mut app, KeyCode::Enter);
    let lines = app.hosting.settings.all();
    let at = lines.iter().position(|r| r.key == key).unwrap();
    app.hosting.settings.select(at);
    let effects = press(&mut app, KeyCode::Enter);
    (app, effects)
}

/// The list of builds of a Paper server, newest first.
fn choosing_a_build(count: usize) -> App {
    let (mut app, effects) = on_setting(paper(), "core-version");
    assert!(matches!(
        host_effect(&effects),
        HostEffect::Builds(name, ServerCore::Paper, version) if name == "my" && version == "1.21.1"
    ));
    let builds = (0..count).map(|i| ((133 - i).to_string(), i > 0));
    let builds = Ok(builds.collect());
    reply(
        &mut app,
        HostReply::Builds("my".into(), ServerCore::Paper, "1.21.1".into(), builds),
    );
    app
}

#[test]
fn the_core_of_a_server_is_chosen_from_a_list() {
    let mut app = hosting(vec![paper()], &[]);
    let shown = text(&mut app, 100, 24);
    assert!(shown.contains("Paper 133 · localhost:25565"), "{shown}");

    // The present one changes nothing
    let (mut app, _) = on_setting(paper(), "core");
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert!(matches!(app.overlay, Overlay::None));

    let (mut app, _) = on_setting(paper(), "core");
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    let shown = text(&mut app, 80, 24);
    assert!(shown.contains("backed up"), "{shown}");
    let effects = press(&mut app, KeyCode::Char('y'));
    let change = ["server", "edit", "--core=folia", "--", "my"];
    assert_eq!(words(&effects), change);

    // The newest stable one, then one of the list
    let mut app = choosing_a_build(2);
    let shown = text(&mut app, 80, 24);
    assert!(shown.contains("132  stable"), "{shown}");
    press(&mut app, KeyCode::Enter);
    let effects = press(&mut app, KeyCode::Char('y'));
    let change = ["server", "edit", "--update-core", "--", "my"];
    assert_eq!(words(&effects), change);
    let mut app = choosing_a_build(2);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    let effects = press(&mut app, KeyCode::Char('y'));
    let change = ["server", "edit", "--core-version=133", "--", "my"];
    assert_eq!(words(&effects), change);
}

#[test]
fn a_running_server_and_vanilla_offer_no_list() {
    let mut my = paper();
    my.state = ServerState::Running;
    let (mut app, effects) = on_setting(my, "core");
    assert!(effects.is_empty());
    assert!(matches!(app.overlay, Overlay::None));
    let shown = text(&mut app, 80, 24);
    assert!(shown.contains("stop it first"), "{shown}");

    let (mut app, effects) = on_setting(row("my", ServerState::Stopped), "core-version");
    assert!(effects.is_empty());
    let shown = text(&mut app, 80, 24);
    assert!(shown.contains("choose a core first"), "{shown}");
}

/// On the tab of the plugins of a Paper server, with one plugin.
fn with_plugins() -> App {
    let mut my = row("my", ServerState::Stopped);
    my.core = ServerCore::Paper;
    my.content = Some(ServerContent::Of(ServerCore::Paper));
    let mut app = hosting(vec![my], &[]);
    for _ in 0..3 {
        press(&mut app, KeyCode::Char('l'));
    }
    let plugin = ContentRow {
        path: "/servers/my/plugins/Tool.jar".into(),
        file: "Tool.jar".into(),
        name: "Tool".into(),
        enabled: true,
        ..Default::default()
    };
    reply(&mut app, HostReply::Content("my".into(), Ok(vec![plugin])));
    app
}

#[test]
#[cfg(feature = "resman-plugins")]
fn the_plugins_of_a_server_are_changed_and_searched_for() {
    let mut app = with_plugins();
    assert_eq!(app.hosting.tab, HostTab::Content);
    assert!(text(&mut app, 100, 30).contains("Plugins"));
    press(&mut app, KeyCode::Enter);
    let effects = press(&mut app, KeyCode::Char(' '));
    assert!(
        matches!(&effects[..], [Effect::Host(HostEffect::ToggleContent(name, _))] if name == "my"),
        "{effects:?}"
    );
    app.on_reply(Reply::JobDone(Ok("disabled Tool.jar".into())));
    press(&mut app, KeyCode::Char('d'));
    assert!(matches!(app.overlay, Overlay::Confirm { .. }));
    press(&mut app, KeyCode::Char('n'));
    let effects = press(&mut app, KeyCode::Char('u'));
    assert!(
        matches!(&effects[..], [Effect::Host(HostEffect::PlanUpgrade(_, name))] if name == "my"),
        "{effects:?}"
    );
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('a'));
    assert_eq!(app.screen, Screen::Modrinth);
    assert_eq!(app.search.filters.kind, "plugin");
    assert_eq!(app.search.filters.loader, "paper spigot bukkit");
    assert_eq!(app.search.filters.game_version, "1.21.1");
    assert!(text(&mut app, 100, 30).contains("server my"));
    assert_eq!(app.context().content_server, Some(("my".into(), "plugins")));

    // Another screen and the selection counts again
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('1'));
    press(&mut app, KeyCode::Char('3'));
    assert_eq!(app.search.server, None);
    assert_eq!(app.search.filters.loader, "fabric");
}

#[test]
#[cfg(feature = "resman-plugins")]
fn a_server_is_searched_for_on_modrinth_only() {
    let mut app = with_plugins();
    app.search.filters.site = Site::CurseForge;
    press(&mut app, KeyCode::Char('a'));
    assert_eq!(app.search.filters.site, Site::Modrinth);
    assert_eq!(app.search.filters.kind, "plugin");
    press(&mut app, KeyCode::Esc);
    assert!(press(&mut app, KeyCode::Char('c')).is_empty());
    assert_eq!(app.search.filters.site, Site::Modrinth);
}

#[test]
fn w_says_why_a_crashed_server_crashed() {
    let mut app = hosting(vec![row("my", ServerState::Crashed)], &[]);
    let effects = press(&mut app, KeyCode::Char('w'));
    assert_eq!(words(&effects), ["crash", "--server=my"]);
    let mut app = running();
    assert!(press(&mut app, KeyCode::Char('w')).is_empty());
}

#[test]
fn the_public_ip_is_asked_by_a_key_and_never_offline() {
    let mut app = running();
    let effects = press(&mut app, KeyCode::Char('i'));
    assert_eq!(
        words(&effects),
        ["server", "status", "--public-ip", "--", "my"]
    );
    let mut app = running();
    app.offline = true;
    assert!(press(&mut app, KeyCode::Char('i')).is_empty());
    assert!(app.status.error);
}

#[test]
fn the_settings_say_what_waits_for_a_restart() {
    let drawn = |waiting: Option<Vec<String>>| {
        let mut my = row("my", ServerState::Running);
        my.waiting = waiting;
        let mut app = hosting(vec![my], &[]);
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Right);
        super::draw::text(&mut app, 120, 40)
    };
    let changed = drawn(Some(vec!["ram".into(), "motd".into()]));
    assert!(changed.contains("Waits for a restart (r): ram, motd."));
    assert!(drawn(None).contains("A change needs a restart"));
    assert!(!drawn(Some(Vec::new())).contains("restart (r)"));
}

#[test]
fn a_directory_that_is_no_server_only_offers_to_be_set_up() {
    let mut app = hosting(vec![found("beta 1.7.3")], &[]);
    let shown = text(&mut app, 100, 30);
    assert!(
        shown.contains("not set up") && shown.contains("b1.7.3"),
        "{shown}"
    );
    assert!(!shown.contains("Console"), "{shown}");
    for key in "srpdmiwabu/".chars() {
        let effects = press(&mut app, KeyCode::Char(key));
        assert!(effects.is_empty(), "{key}: {effects:?}");
        assert!(matches!(app.overlay, Overlay::None), "{key}");
    }
    assert!(press(&mut app, KeyCode::Right).is_empty() && !app.hosting.focus);
    press(&mut app, KeyCode::Enter);
    let Overlay::Form(form) = &app.overlay else {
        panic!("no form");
    };
    assert_eq!(form.spec.title(), "server adopt");
    assert_eq!(form.value("name").as_deref(), Some("beta 1.7.3"));
    assert_eq!(form.value("version_id").as_deref(), Some("b1.7.3"));
    assert_eq!(form.value("jar").as_deref(), Some("beta.jar"));
    assert!(form.build().unwrap().terminal);
}

#[test]
fn choosing_a_jar_of_your_own_opens_the_form_for_it() {
    let (mut app, _) = on_setting(row("my", ServerState::Stopped), "core");
    let at = ServerCore::ALL
        .iter()
        .position(|c| *c == ServerCore::Custom);
    for _ in 0..at.unwrap() {
        press(&mut app, KeyCode::Down);
    }
    press(&mut app, KeyCode::Enter);
    let Overlay::Form(form) = &app.overlay else {
        panic!("no form");
    };
    assert_eq!(form.spec.title(), "server edit");
    assert_eq!(form.value("core").as_deref(), Some("custom"));
}

fn own(content: Option<ServerContent>) -> HostRow {
    let mut my = row("my", ServerState::Stopped);
    my.core = ServerCore::Custom;
    my.jar = Some("core.jar".into());
    my.content = content;
    my
}

/// On the fourth tab, which has the mods or plugins.
fn on_content(server: HostRow) -> App {
    let mut app = hosting(vec![server], &[]);
    for _ in 0..3 {
        press(&mut app, KeyCode::Char('l'));
    }
    assert_eq!(app.hosting.tab, HostTab::Content);
    reply(&mut app, HostReply::Content("my".into(), Ok(Vec::new())));
    app
}

fn menu_of(app: &App) -> Vec<String> {
    let Overlay::Menu { list, .. } = &app.overlay else {
        panic!("no list");
    };
    list.all().iter().map(|i| i.label.clone()).collect()
}

#[test]
fn a_custom_server_has_the_tab_of_what_it_loads() {
    let mut app = on_content(own(Some(ServerContent::Plugins)));
    let shown = text(&mut app, 100, 24);
    assert!(
        shown.contains("Plugins") && shown.contains("No plugins"),
        "{shown}"
    );
    press(&mut app, KeyCode::Char('a'));
    assert_eq!(app.screen, Screen::Modrinth);
}

#[test]
fn what_a_jar_loads_is_chosen_where_it_is_not_known() {
    for key in [KeyCode::Char('a'), KeyCode::Enter] {
        let mut app = on_content(own(None));
        let shown = text(&mut app, 100, 24);
        assert!(
            shown.contains("Mods") && shown.contains("not known"),
            "{shown}"
        );
        press(&mut app, key);
        assert_eq!(app.screen, Screen::Hosting);
        let menu = menu_of(&app);
        assert_eq!(menu[0], "Automatic", "{menu:?}");
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        let effects = press(&mut app, KeyCode::Enter);
        assert_eq!(
            words(&effects),
            ["server", "edit", "--loads=fabric", "--", "my"]
        );
    }
}

#[test]
fn modrinth_needs_the_loader_of_a_jar() {
    let mut app = on_content(own(Some(ServerContent::Mods)));
    for key in ['a', 'u'] {
        assert!(press(&mut app, KeyCode::Char(key)).is_empty());
        assert_eq!(app.screen, Screen::Hosting);
    }
    let shown = text(&mut app, 100, 24);
    assert!(shown.contains("choose the loader"), "{shown}");

    let (app, _) = on_setting(own(Some(ServerContent::Mods)), "loads");
    assert_eq!(menu_of(&app).len(), 1 + ServerContent::ALL.len());
}

/// Chooses the entry of the menu `m` of the selected server.
fn menu_form(app: &mut App, label: &str) -> Box<Form> {
    press(app, KeyCode::Char('m'));
    let at = menu_of(app).iter().position(|l| l == label).unwrap();
    for _ in 0..at {
        press(app, KeyCode::Down);
    }
    press(app, KeyCode::Enter);
    match std::mem::take(&mut app.overlay) {
        Overlay::Form(form) => form,
        other => panic!("{other:?}"),
    }
}

fn submitted(app: &mut App, mut form: Box<Form>, field: &str, value: &str) -> Vec<Effect> {
    form.set(field, value);
    app.overlay = Overlay::Form(form);
    press(app, KeyCode::Enter)
}

#[test]
fn a_server_is_renamed_from_its_menu() {
    let mut app = running();
    let form = menu_form(&mut app, "Rename");
    assert_eq!(form.spec.title(), "server rename");
    assert_eq!(form.value("name").as_deref(), Some("my"));
    let effects = submitted(&mut app, form, "new_name", "new");
    assert_eq!(words(&effects), ["server", "rename", "my", "new"]);
    assert_eq!(app.hosting.wanted.as_deref(), Some("new"));
}

#[test]
fn a_server_is_copied_from_its_menu() {
    let mut app = running();
    let form = menu_form(&mut app, "Make a copy");
    let effects = submitted(&mut app, form, "new_name", "two");
    assert_eq!(words(&effects), ["server", "clone", "my", "two"]);
    assert_eq!(app.hosting.wanted.as_deref(), Some("two"));
}

#[test]
fn a_world_is_imported_into_a_server_after_a_yes() {
    let mut app = running();
    let form = menu_form(&mut app, "Import a world");
    assert_eq!(form.spec.title(), "server world import");
    assert!(submitted(&mut app, form, "source", "/worlds/a").is_empty());
    let effects = press(&mut app, KeyCode::Char('y'));
    let words = words(&effects);
    assert_eq!(words[..3], ["server", "world", "import"]);
    assert!(words.contains(&"--yes".to_string()), "{words:?}");
}

#[test]
fn the_schedule_of_backups_is_a_setting() {
    let mut server = row("my", ServerState::Running);
    server.backup_every = Some(6);
    let (mut app, _) = on_setting(server, "backup-every");
    app.on_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    press(&mut app, KeyCode::Char('2'));
    let effects = press(&mut app, KeyCode::Enter);
    assert_eq!(
        words(&effects),
        ["server", "edit", "--backup-every=2", "--", "my"]
    );
}

#[cfg(feature = "resman-worlds")]
#[test]
fn a_world_of_an_instance_is_played_with_friends() {
    let mut app = app();
    press(&mut app, KeyCode::Char('2'));
    let worlds = ContentKind::ALL.iter().position(|k| k.is_worlds()).unwrap();
    let mut effects = Vec::new();
    for _ in 0..worlds {
        effects = press(&mut app, KeyCode::Right);
        if let [Effect::LoadContent(n, ..)] = effects[..] {
            app.on_reply(Reply::Content(n, Ok(Vec::new())));
        }
    }
    let [Effect::LoadContent(n, _, ContentKind::Worlds)] = effects[..] else {
        panic!("{effects:?}");
    };
    let world = ContentRow {
        file: "home".into(),
        enabled: true,
        ..Default::default()
    };
    app.on_reply(Reply::Content(n, Ok(vec![world])));
    let form = menu_form(&mut app, "Play with friends (make a server)");
    assert_eq!(form.spec.title(), "server create");
    assert_eq!(form.value("from_instance").as_deref(), Some("fun"));
    assert_eq!(form.value("world").as_deref(), Some("home"));
}

#[test]
fn a_newer_release_is_not_asked_about_offline() {
    let mut app = app();
    app.offline = true;
    app.overlay = Overlay::Form(Box::new(Form::of("update-check").unwrap()));
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert!(matches!(&app.overlay, Overlay::Form(f) if f.error.is_some()));
}
