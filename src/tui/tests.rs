use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::style::Color;
use rmlib::extra::instances::Instances;

use super::app::*;
use super::tasks::{Tasks, read_tail};
use super::text::{clean, clean_lines, sanitize};
use super::ui::{Theme, draw};

fn press(app: &mut App, code: KeyCode) -> Vec<Effect> {
    app.on_key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn typed(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

fn row(name: &str, loader: Option<&'static str>) -> InstanceRow {
    InstanceRow {
        name: name.into(),
        version: "1.21.1".into(),
        loader,
        details: vec!["Minecraft: 1.21.1".into()],
        ..Default::default()
    }
}

/// An app with the instances `fun` (Fabric) and `plain` loaded.
fn app() -> App {
    let mut app = App::default();
    let effects = app.start();
    let [Effect::LoadInstances(n)] = effects[..] else {
        panic!("{effects:?}");
    };
    app.on_reply(Reply::Instances(
        n,
        Ok(vec![row("fun", Some("fabric")), row("plain", None)]),
    ));
    app
}

fn with_mods() -> App {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('2'));
    let [Effect::LoadMods(n, ref name)] = effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(name, "fun");
    app.on_reply(Reply::Mods(
        n,
        Ok(vec![ModRow {
            path: "/m/a.jar".into(),
            file: "a.jar".into(),
            enabled: true,
            ..Default::default()
        }]),
    ));
    app
}

#[test]
fn destructive_actions_ask_first() {
    let mut app = app();
    for other in [KeyCode::Char('n'), KeyCode::Esc, KeyCode::Char('q')] {
        assert!(press(&mut app, KeyCode::Char('d')).is_empty());
        assert!(matches!(app.overlay, Overlay::Confirm { .. }));
        // Enter is not a yes
        assert!(press(&mut app, KeyCode::Enter).is_empty());
        assert!(press(&mut app, other).is_empty());
        assert!(matches!(app.overlay, Overlay::None));
    }
    press(&mut app, KeyCode::Char('d'));
    let effects = press(&mut app, KeyCode::Char('y'));
    assert!(matches!(&effects[..], [Effect::Delete(name)] if name == "fun"));
    assert!(app.job.is_some());

    // One change at a time
    press(&mut app, KeyCode::Char('d'));
    assert!(press(&mut app, KeyCode::Char('y')).is_empty());
    assert!(app.status.error);
    assert!(press(&mut app, KeyCode::Char('p')).is_empty());

    let effects = app.on_reply(Reply::JobDone(Ok("deleted fun".into())));
    assert!(matches!(effects[0], Effect::LoadInstances(_)));
    assert!(app.job.is_none());

    let mut app = with_mods();
    assert!(press(&mut app, KeyCode::Char('d')).is_empty());
    let effects = press(&mut app, KeyCode::Char('y'));
    assert!(matches!(effects[..], [Effect::Remove(_)]));
}

#[test]
fn ctrl_c_quits_from_anywhere() {
    let mut app = app();
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for keys in ["", "n", "?", "3"] {
        typed(&mut app, keys);
        assert!(matches!(app.on_key(ctrl_c)[..], [Effect::Quit]));
    }
}

#[test]
fn play_and_instance_actions() {
    let mut app = app();
    assert!(matches!(
        &press(&mut app, KeyCode::Char('P'))[..],
        [Effect::Play { name, offline: true }] if name == "fun"
    ));
    press(&mut app, KeyCode::Char('c'));
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(&effects[..], [Effect::Clone(a, b)] if a == "fun" && b == "fun-copy"));
    // The copy is selected once it is listed
    let effects = app.on_reply(Reply::JobDone(Ok(String::new())));
    let Effect::LoadInstances(n) = effects[0] else {
        panic!()
    };
    let rows = vec![row("a", None), row("fun", None), row("fun-copy", None)];
    app.on_reply(Reply::Instances(n, Ok(rows)));
    assert_eq!(app.selected().unwrap().name, "fun-copy");

    press(&mut app, KeyCode::Char('s'));
    typed(&mut app, "before");
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(&effects[..], [Effect::Snapshot(_, m)] if m == "before"));
}

#[test]
fn the_form_creates_an_instance() {
    let mut app = app();
    press(&mut app, KeyCode::Char('n'));
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert!(app.status.error);
    typed(&mut app, "new one");
    press(&mut app, KeyCode::Tab);
    // q and ? are text here
    typed(&mut app, "1.21.1");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Right);
    let effects = press(&mut app, KeyCode::Enter);
    assert!(
        matches!(&effects[..], [Effect::Create { name, version, loader, .. }]
            if name == "new one" && version == "1.21.1" && *loader == LOADERS[1 % LOADERS.len()]),
        "{effects:?}"
    );
}

#[test]
fn stale_answers_are_ignored() {
    let mut app = app();
    let first = press(&mut app, KeyCode::Char('R'));
    let second = press(&mut app, KeyCode::Char('R'));
    let (Effect::LoadInstances(old), Effect::LoadInstances(new)) = (&first[0], &second[0]) else {
        panic!()
    };
    app.on_reply(Reply::Instances(*old, Ok(Vec::new())));
    assert_eq!(app.instances.items.len(), 2);
    app.on_reply(Reply::Instances(*new, Ok(Vec::new())));
    assert!(app.instances.items.is_empty());
    assert!(app.selected().is_none());
    // Nothing to act on, nothing to crash on
    for c in ['p', 'd', 'c', 's', 'r', 'j', 'k'] {
        assert!(press(&mut app, KeyCode::Char(c)).is_empty());
    }
}

#[test]
fn a_cancelled_plan_does_not_appear() {
    let mut app = with_mods();
    let effects = press(&mut app, KeyCode::Char('u'));
    let [Effect::PlanUpgrade(n, _)] = effects[..] else {
        panic!("{effects:?}");
    };
    assert!(matches!(
        press(&mut app, KeyCode::Esc)[..],
        [Effect::CancelFetch]
    ));
    app.on_reply(Reply::Plan(n, Ok(PlanView::default())));
    assert!(matches!(app.overlay, Overlay::None));
}

#[test]
fn a_plan_is_applied_only_when_it_can_be() {
    let mut app = with_mods();
    for (empty, blocked, applies) in [
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ] {
        let effects = press(&mut app, KeyCode::Char('u'));
        let [Effect::PlanUpgrade(n, _)] = effects[..] else {
            panic!("{effects:?}");
        };
        let view = PlanView {
            empty,
            blocked,
            ..Default::default()
        };
        // Keys typed while waiting must not answer the question
        assert!(matches!(
            app.on_reply(Reply::Plan(n, Ok(view)))[..],
            [Effect::FlushInput]
        ));
        let effects = press(&mut app, KeyCode::Char('y'));
        assert_eq!(matches!(effects[..], [Effect::Apply(_)]), applies);
        press(&mut app, KeyCode::Esc);
    }
}

#[test]
fn search_is_filtered_for_the_instance() {
    let mut app = app();
    press(&mut app, KeyCode::Char('3'));
    assert!(app.search.editing);
    typed(&mut app, "sodium q?");
    app.on_paste(" x\ny");
    let effects = press(&mut app, KeyCode::Enter);
    let [
        Effect::Search {
            request,
            ref query,
            ref game_version,
            loader,
        },
    ] = effects[..]
    else {
        panic!("{effects:?}");
    };
    assert_eq!(
        (query.as_str(), game_version.as_str(), loader),
        ("sodium q? xy", "1.21.1", "fabric")
    );
    let hit = Hit {
        id: "AAA".into(),
        ..Default::default()
    };
    app.on_reply(Reply::Search(request, Ok(vec![hit])));
    let effects = press(&mut app, KeyCode::Char('i'));
    assert!(matches!(&effects[..], [Effect::PlanInstall(_, i, p)] if i == "fun" && p == "AAA"));

    // Without a loader there is nothing to look for
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('j'));
    press(&mut app, KeyCode::Char('3'));
    assert!(app.search.results.items.is_empty());
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert!(app.status.error);
}

#[test]
fn logs_scroll_follow_and_search() {
    let mut app = app();
    app.size = (80, 24);
    let effects = press(&mut app, KeyCode::Char('4'));
    let [Effect::LoadLog(n, ..), Effect::Crash(..)] = effects[..] else {
        panic!("{effects:?}");
    };
    let mut lines: Vec<String> = (0..100).map(|i| format!("line {i}")).collect();
    lines[10] = "Needle here".into();
    app.on_reply(Reply::Log(n, Ok(Some((lines, None)))));
    let bottom = 100 - app.page();
    assert_eq!(app.logs.top, bottom);
    // Following reads the file again
    assert!(matches!(app.tick()[..], [Effect::LoadLog(..)]));
    press(&mut app, KeyCode::Up);
    assert!(!app.logs.follow);
    assert_eq!(app.logs.top, bottom - 1);
    press(&mut app, KeyCode::Char('/'));
    typed(&mut app, "needle");
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.logs.found, Some(10));
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(app.logs.found, Some(10));
    press(&mut app, KeyCode::Char('G'));
    assert!(app.logs.follow);
    assert_eq!(app.logs.top, bottom);
    assert!(matches!(
        press(&mut app, KeyCode::Char('s'))[..],
        [Effect::LoadLog(_, _, LogSource::Game, None)]
    ));
}

#[test]
fn rollback_is_chosen_compared_and_confirmed() {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('r'));
    let [Effect::LoadSnapshots(n, _)] = effects[..] else {
        panic!("{effects:?}");
    };
    let rows = vec![SnapshotRow {
        id: 3,
        label: "3".into(),
    }];
    app.on_reply(Reply::Snapshots(n, Ok((rows, false))));
    let effects = press(&mut app, KeyCode::Enter);
    let [Effect::PlanRollback(n, _, 3)] = effects[..] else {
        panic!("{effects:?}");
    };
    let changes = vec!["remove   mods/x.jar".into()];
    app.on_reply(Reply::RollbackPlan(n, Ok(("fun".into(), 3, changes))));
    assert!(matches!(
        press(&mut app, KeyCode::Char('y'))[..],
        [Effect::Rollback(_, 3)]
    ));
}

#[test]
fn text_from_outside_is_made_safe() {
    assert_eq!(
        sanitize("\u{1b}[31mred\u{1b}[0m\u{1b}]0;title\u{7}\u{1b}]8;;u\u{1b}\\ok\u{1b}(B\r\u{8}"),
        "redok"
    );
    assert_eq!(sanitize("a\tb\u{202e}c\u{9b}2Jd\u{1b}"), "a   bcd");
    assert_eq!(sanitize("\u{1b}]unterminated"), "");
    assert_eq!(sanitize("привет 漢字"), "привет 漢字");
    assert!(!clean("--accessToken s3cretvalue1234567890").contains("s3cret"));
    let lines = clean_lines("one\n\u{1b}[2Jtwo --accessToken s3cretvalue1234567890\n");
    assert_eq!(lines.len(), 2);
    assert!(lines[1].starts_with("two") && !lines[1].contains("s3cret"));
}

#[test]
fn a_log_is_read_from_its_end_and_only_when_it_changed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("latest.log");
    let (lines, stamp) = read_tail(&path, None).unwrap().unwrap();
    assert_eq!((lines[0].as_str(), stamp), ("no latest.log yet", None));
    let long = "x".repeat(1024);
    let mut text: String = (0..2000).map(|i| format!("{i} {long}\n")).collect();
    text.push_str("\u{1b}[31mlast\n");
    std::fs::write(&path, text).unwrap();
    let (lines, stamp) = read_tail(&path, None).unwrap().unwrap();
    assert!(lines.len() < 1100);
    assert!(lines[0].ends_with(&long));
    assert_eq!(lines.last().unwrap(), "last");
    assert!(read_tail(&path, stamp).unwrap().is_none());
}

fn screen(app: &App, width: u16, height: u16, color: bool) -> (String, bool) {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| draw(frame, app, Theme { color }))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let colored = buffer
        .content()
        .iter()
        .any(|c| c.fg != Color::Reset || c.bg != Color::Reset);
    let text = buffer
        .content()
        .chunks(usize::from(width).max(1))
        .map(|row| row.iter().map(|c| c.symbol()).collect::<String>() + "\n")
        .collect();
    (text, colored)
}

/// Every screen and overlay.
fn states() -> Vec<App> {
    let mut all = vec![App::default(), app(), with_mods()];
    for keys in ["n", "d", "c", "s", "?", "3", "4"] {
        let mut app = app();
        typed(&mut app, keys);
        all.push(app);
    }
    let mut wide = app();
    wide.instances.items[0].name = "漢字".repeat(60);
    wide.instances.items[0].pack = "p".repeat(500);
    wide.status.text = "s".repeat(500);
    all.push(wide);
    for overlay in [
        Overlay::Plan(PlanView {
            page: Page {
                title: "Plan".into(),
                lines: vec!["漢".repeat(300); 100],
                scroll: 99,
            },
            ..Default::default()
        }),
        Overlay::Details {
            id: "A".into(),
            page: Page::default(),
        },
        Overlay::Snapshots {
            instance: "fun".into(),
            list: List::default(),
        },
    ] {
        let mut app = app();
        app.overlay = overlay;
        all.push(app);
    }
    let mut crash = app();
    typed(&mut crash, "4c");
    all.push(crash);
    all
}

#[test]
fn draws_at_any_size() {
    for mut app in states() {
        for (width, height) in [
            (0, 0),
            (1, 1),
            (10, 3),
            (29, 24),
            (30, 8),
            (31, 9),
            (80, 24),
            (200, 60),
        ] {
            app.size = (width, height);
            screen(&app, width, height, true);
        }
    }
}

#[test]
fn shows_the_state_at_80x24() {
    let (text, colored) = screen(&app(), 80, 24, true);
    for wanted in [
        "1 Instances",
        "fun",
        "vanilla",
        "Details",
        "Minecraft: 1.21.1",
        "p play",
    ] {
        assert!(text.contains(wanted), "{wanted}\n{text}");
    }
    assert!(colored);
    assert!(screen(&with_mods(), 80, 24, true).0.contains("[on]  a.jar"));
    let (small, _) = screen(&app(), 20, 5, true);
    assert!(small.contains("Terminal"));
    let mut help = app();
    typed(&mut help, "?");
    assert!(screen(&help, 80, 24, true).0.contains("switch screen"));
}

#[test]
fn no_color_uses_none() {
    for app in states() {
        assert!(!screen(&app, 80, 24, false).1);
    }
}

#[tokio::test]
async fn work_happens_on_tasks_and_answers() {
    let dir = tempfile::tempdir().unwrap();
    let instances = Instances::at(dir.path());
    let (sender, mut replies) = tokio::sync::mpsc::unbounded_channel();
    let mut tasks = Tasks::new(instances.clone(), sender);
    let mut app = App::default();
    let mut effects = app.start();
    typed(&mut app, "n");
    typed(&mut app, "fun");
    press(&mut app, KeyCode::Tab);
    typed(&mut app, "1.21.1");
    effects.extend(press(&mut app, KeyCode::Enter));
    while !effects.is_empty() {
        for effect in std::mem::take(&mut effects) {
            tasks.run(effect);
            let reply = replies.recv().await.unwrap();
            effects.extend(app.on_reply(reply));
        }
    }
    assert_eq!(instances.names().unwrap(), ["fun"]);
    assert_eq!(app.selected().unwrap().version, "1.21.1");
    assert!(app.job.is_none() && !app.status.error, "{:?}", app.status);
}

#[test]
fn esc_cancels_a_search_and_drops_its_answer() {
    let mut app = app();
    press(&mut app, KeyCode::Char('3'));
    typed(&mut app, "sodium");
    let effects = press(&mut app, KeyCode::Enter);
    let [Effect::Search { request, .. }] = effects[..] else {
        panic!("{effects:?}");
    };
    assert!(matches!(
        press(&mut app, KeyCode::Esc)[..],
        [Effect::CancelSearch]
    ));
    assert_eq!(app.screen, Screen::Search);
    assert!(!app.search.results.loading);
    assert_eq!(app.status.text, "search cancelled");
    app.on_reply(Reply::Search(request, Ok(vec![Hit::default()])));
    assert!(app.search.results.items.is_empty());
}

#[test]
fn a_slash_does_not_start_the_query() {
    let mut app = app();
    press(&mut app, KeyCode::Char('3'));
    assert!(app.search.editing);
    typed(&mut app, "/iris/x");
    assert_eq!(app.search.query, "iris/x");
}

#[test]
fn the_help_covers_the_whole_body() {
    let mut app = app();
    typed(&mut app, "?");
    let (text, _) = screen(&app, 80, 24, true);
    for line in text.lines().skip(1).take(21) {
        let mut chars = line.chars();
        assert!(matches!(chars.next(), Some('┌' | '│' | '└')), "{text}");
        assert!(!matches!(chars.next(), Some('│' | 'l')), "{text}");
        assert!(
            matches!(line.chars().last(), Some('┐' | '│' | '┘')),
            "{text}"
        );
    }
}

#[test]
fn a_long_name_of_a_disabled_mod_is_whole() {
    let mut app = with_mods();
    let name = "sodium-extra-fabric-mc1.21.1-0.6.13+build.42.jar";
    app.mods.items[0].file = format!("{name}.disabled");
    app.mods.items[0].enabled = false;
    let (text, _) = screen(&app, 80, 24, true);
    assert!(text.contains(&format!("[off] {name} ")), "{text}");

    // However long the name and small the screen, the state stays and a cut shows
    app.mods.items[0].file = format!("{}.jar.disabled", "sodium-fabric-".repeat(9));
    for (width, height) in [(30, 8), (80, 24), (120, 30)] {
        app.size = (width, height);
        let (text, _) = screen(&app, width, height, false);
        let row = text.lines().find(|l| l.contains("sodium")).unwrap();
        assert!(row.contains("[off] sodium"), "{text}");
        assert!(row.contains('…'), "{text}");
    }
}

#[tokio::test]
async fn details_show_the_settings_and_the_time_played() {
    let dir = tempfile::tempdir().unwrap();
    let instances = Instances::at(dir.path());
    let config = rmlib::extra::profiles::InstanceConfig {
        version_id: Some("1.21.1".into()),
        ..Default::default()
    };
    instances.create("fun", &config).unwrap();
    let mut settings = instances.launch_settings("fun").unwrap();
    settings.wrapper = Some("mangohud".into());
    settings.env.insert("API_KEY".into(), "hunter2".into());
    instances.set_launch_settings("fun", &settings).unwrap();
    let played = dir.path().join("fun/rml-playtime");
    std::fs::create_dir_all(&played).unwrap();
    std::fs::write(
        played.join("total.json"),
        r#"{"launches":3,"total_seconds":3900,"last_session_seconds":60,"last_played":0}"#,
    )
    .unwrap();

    let (sender, mut replies) = tokio::sync::mpsc::unbounded_channel();
    let mut tasks = Tasks::new(instances, sender);
    let mut app = App::default();
    for effect in app.start() {
        tasks.run(effect);
    }
    app.on_reply(replies.recv().await.unwrap());
    let details = app.selected().unwrap().details.join("\n");
    for wanted in [
        "Playtime:  1h 5m (3 launches)",
        "Wrapper:   mangohud",
        "Env:       API_KEY",
    ] {
        assert!(details.contains(wanted), "{details}");
    }
    assert!(!details.contains("hunter2"));
}
