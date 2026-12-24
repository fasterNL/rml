use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::*;

fn args(effects: &[Effect]) -> Vec<String> {
    let (Effect::Terminal(run, _) | Effect::Exec(run)) = &effects[0] else {
        panic!("{effects:?}");
    };
    let text = |a: &std::ffi::OsString| a.to_string_lossy().into_owned();
    run.args.iter().map(text).collect()
}

fn directory(app: &mut App) {
    app.library
        .select_where(|r| r.target.kind == TargetKind::Directory);
}

#[test]
fn destructive_actions_ask_first() {
    let mut app = app();
    for other in [KeyCode::Char('n'), KeyCode::Esc, KeyCode::Char('q')] {
        press(&mut app, KeyCode::Char('d'));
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
    assert!(matches!(effects[0], Effect::LoadLibrary(_)));
    assert!(app.job.is_none());

    let mut app = with_mods();
    assert!(press(&mut app, KeyCode::Char('d')).is_empty());
    let effects = press(&mut app, KeyCode::Char('y'));
    assert!(matches!(effects[..], [Effect::Remove(_)]));
}

#[test]
fn a_destructive_command_asks_and_answers_for_itself() {
    let mut app = app();
    typed(&mut app, "8/instance delete");
    press(&mut app, KeyCode::Enter);
    let Overlay::Form(form) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    assert_eq!(form.spec.title(), "instance delete");
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.overlay, Overlay::Confirm { .. }));
    let args = args(&press(&mut app, KeyCode::Char('y')));
    assert_eq!(args[..2], ["instance", "delete"]);
    assert!(args.iter().any(|a| a == "--yes"), "{args:?}");
    assert!(args.iter().any(|a| a.contains("fun")), "{args:?}");
    assert!(matches!(app.overlay, Overlay::Console));

    // Bounded memory
    for _ in 0..8 {
        app.on_reply(Reply::Output(vec!["deleted".into(); 1000]));
    }
    assert!(app.console.lines.len() <= 5000);
    assert!(matches!(
        press(&mut app, KeyCode::Esc)[..],
        [Effect::StopExec]
    ));
    app.on_reply(Reply::Exited(Err("stopped".into())));
    assert!(app.job.is_none() && app.status.error);
    press(&mut app, KeyCode::Esc);
    assert!(matches!(app.overlay, Overlay::None));
    // The output can be opened again
    press(&mut app, KeyCode::Char('!'));
    assert!(matches!(app.overlay, Overlay::Console));
}

#[test]
fn ctrl_c_quits_from_anywhere() {
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for keys in ["", "n", "?", "3", "o", "8/x", "m"] {
        let mut app = app();
        typed(&mut app, keys);
        assert!(matches!(app.on_key(ctrl_c)[..], [Effect::Quit]));
    }
}

#[test]
fn every_target_plays() {
    let mut app = app();
    let run = args(&press(&mut app, KeyCode::Char('P')));
    assert_eq!(run, ["run", "--offline", "--instance-name=fun"]);
    app.offline = true;
    let run = args(&press(&mut app, KeyCode::Char('p')));
    assert!(run.contains(&"--offline".to_string()));
    app.offline = false;

    // Nothing says what to run in a bare directory: the form asks
    directory(&mut app);
    assert!(press(&mut app, KeyCode::Char('p')).is_empty());
    assert!(matches!(app.overlay, Overlay::Form(_)));
    press(&mut app, KeyCode::Esc);

    app.library
        .select_where(|r| r.target.kind == TargetKind::Version);
    let run = args(&press(&mut app, KeyCode::Char('p')));
    assert_eq!(run[0], "run");
    assert!(run.iter().any(|a| a == "1.21.1"), "{run:?}");

    // Every flag of `run`, filled in for the selection
    app.library.select_where(|r| r.target.name == "fun");
    press(&mut app, KeyCode::Char('o'));
    let Overlay::Form(form) = &app.overlay else {
        panic!();
    };
    assert_eq!(form.spec.title(), "run");
    assert!(form.preview().contains("fun"), "{}", form.preview());
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(&effects[..], [Effect::Terminal(..)]));
}

#[test]
fn instance_actions() {
    let mut app = app();
    press(&mut app, KeyCode::Char('c'));
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(&effects[..], [Effect::Clone(a, b)] if a == "fun" && b == "fun-copy"));
    // The copy is selected once it is listed
    let effects = app.on_reply(Reply::JobDone(Ok(String::new())));
    let Effect::LoadLibrary(n) = effects[0] else {
        panic!()
    };
    let rows = ["a", "fun", "fun-copy"].map(|name| target(TargetKind::Instance, name, None));
    app.on_reply(Reply::Library(n, Ok(rows.to_vec())));
    assert_eq!(app.target().unwrap().name, "fun-copy");

    press(&mut app, KeyCode::Char('s'));
    typed(&mut app, "before");
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(&effects[..], [Effect::Snapshot(_, m)] if m == "before"));
}

#[test]
fn directories_are_added_and_only_taken_off_the_list() {
    let mut app = app();
    press(&mut app, KeyCode::Char('a'));
    let Overlay::Prompt { input, .. } = &mut app.overlay else {
        panic!();
    };
    input.clear();
    app.on_paste("/srv/game");
    let effects = press(&mut app, KeyCode::Enter);
    assert!(matches!(&effects[..], [Effect::AddDirectory(d)] if d.ends_with("srv/game")));
    app.on_reply(Reply::JobDone(Ok(String::new())));
    directory(&mut app);
    let mut effects = press(&mut app, KeyCode::Char('d'));
    if effects.is_empty() {
        effects = press(&mut app, KeyCode::Char('y'));
    }
    assert!(matches!(&effects[..], [Effect::ForgetDirectory(_)]));
}

#[test]
fn the_form_creates_an_instance() {
    let mut app = app();
    press(&mut app, KeyCode::Char('n'));
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert!(app.status.error);
    typed(&mut app, "new one");
    press(&mut app, KeyCode::Tab);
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
    let (Effect::LoadLibrary(old), Effect::LoadLibrary(new)) = (&first[0], &second[0]) else {
        panic!()
    };
    app.on_reply(Reply::Library(*old, Ok(Vec::new())));
    assert_eq!(app.library.len(), 4);
    app.on_reply(Reply::Library(*new, Ok(Vec::new())));
    assert!(app.library.is_empty() && app.target().is_none());
    // Nothing to act on, nothing to crash on
    for c in ['p', 'd', 'c', 's', 'r', 'e', 'j', 'k'] {
        press(&mut app, KeyCode::Char(c));
        press(&mut app, KeyCode::Esc);
    }
}

#[test]
fn the_command_line_chooses_screen_target_and_query() {
    let answer = |app: &mut App, effects: &[Effect], rows: Vec<LibraryRow>| {
        let Effect::LoadLibrary(n) = effects[0] else {
            panic!("{effects:?}");
        };
        app.on_reply(Reply::Library(n, Ok(rows)))
    };
    let rows = ["fun", "plain"].map(|name| target(TargetKind::Instance, name, Some("fabric")));
    let mut app = App::default();
    let effects = app.start(Start {
        screen: Some(Screen::Content),
        target: Some(Wanted::Named(TargetKind::Instance, "plain".into())),
        ..Default::default()
    });
    let effects = answer(&mut app, &effects, rows.to_vec());
    assert!(
        matches!(&effects[..], [Effect::LoadContent(_, t, _)] if t.name == "plain"),
        "{effects:?}"
    );

    let mut app = App::default();
    let effects = app.start(Start {
        query: Some("sodium".into()),
        ..Default::default()
    });
    assert_eq!(app.screen, Screen::Modrinth);
    let effects = answer(&mut app, &effects, rows.to_vec());
    let searched = |e: &Effect| matches!(e, Effect::Search(_, r) if r.query == "sodium");
    assert!(effects.iter().any(searched), "{effects:?}");

    let mut app = App::default();
    app.start(Start {
        missing: Some("/not/there".into()),
        ..Default::default()
    });
    let effects = press(&mut app, KeyCode::Char('y'));
    assert!(matches!(&effects[..], [Effect::MakeDirectory(d)] if d.ends_with("there")));
}

fn plan_request(app: &mut App) -> u64 {
    let effects = press(app, KeyCode::Char('u'));
    let [Effect::PlanUpgrade(n, _)] = effects[..] else {
        panic!("{effects:?}");
    };
    n
}

#[test]
fn a_cancelled_plan_does_not_appear() {
    let mut app = with_mods();
    let n = plan_request(&mut app);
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
        let n = plan_request(&mut app);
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
fn mods_of_an_instance_are_planned_and_the_rest_uses_the_command() {
    let mut app = app();
    press(&mut app, KeyCode::Char('3'));
    assert!(app.search.editing);
    typed(&mut app, "sodium q?");
    app.on_paste(" x\ny");
    let effects = press(&mut app, KeyCode::Enter);
    let Some(Effect::Search(_, request)) = effects.first() else {
        panic!("{effects:?}");
    };
    assert_eq!(
        (
            request.query.as_str(),
            request.game_version.as_str(),
            request.loader.as_str()
        ),
        ("sodium q? xy", "1.21.1", "fabric")
    );

    let mut app = with_hits("mod");
    let effects = press(&mut app, KeyCode::Char('i'));
    assert!(matches!(&effects[..], [Effect::PlanInstall(_, i, p)] if i == "fun" && p == "AAA"));

    let mut app = with_hits("mod");
    directory(&mut app);
    // No loader is known: the form asks
    assert!(press(&mut app, KeyCode::Char('i')).is_empty());
    assert!(matches!(app.overlay, Overlay::Form(_)));

    let mut app = with_hits("resourcepack");
    directory(&mut app);
    assert!(press(&mut app, KeyCode::Char('i')).is_empty());
    let run = args(&press(&mut app, KeyCode::Char('y')));
    assert_eq!(run[..2], ["modrinth", "install"], "{run:?}");
    assert!(run.iter().any(|a| a.contains(".minecraft")), "{run:?}");
}

#[test]
fn esc_cancels_a_search_and_drops_its_answer() {
    let mut app = app();
    press(&mut app, KeyCode::Char('3'));
    // The slash that starts typing is not part of the query
    typed(&mut app, "/iris/x");
    assert_eq!(app.search.query.text(), "iris/x");
    let effects = press(&mut app, KeyCode::Enter);
    let Some(Effect::Search(n, _)) = effects.first() else {
        panic!("{effects:?}");
    };
    assert!(matches!(
        press(&mut app, KeyCode::Esc)[..],
        [Effect::CancelSearch]
    ));
    assert_eq!(app.screen, Screen::Modrinth);
    assert_eq!(app.status.text, "search cancelled");
    app.on_reply(Reply::Search(*n, Ok((vec![Hit::default()], 1))));
    assert!(app.search.results.is_empty() && !app.search.results.loading);
}

#[test]
fn logs_scroll_follow_and_search() {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('6'));
    let n = effects.iter().find_map(|e| match e {
        Effect::LoadLog(n, ..) => Some(*n),
        _ => None,
    });
    let mut lines: Vec<String> = (0..100).map(|i| format!("line {i}")).collect();
    lines[10] = "Needle here".into();
    app.on_reply(Reply::Log(n.unwrap(), Ok(Some((lines, None)))));
    let bottom = 100 - app.page();
    assert_eq!(app.logs.top, bottom);
    // Following reads the file again
    assert!(matches!(app.tick()[..], [Effect::LoadLog(..)]));
    press(&mut app, KeyCode::Up);
    assert!(!app.logs.follow);
    assert_eq!(app.logs.top, bottom - 1);
    typed(&mut app, "/needle");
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
fn settings_are_saved_after_a_yes() {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('7'));
    let [Effect::LoadSettings(n)] = effects[..] else {
        panic!("{effects:?}");
    };
    let row = SettingRow {
        key: "libs_path",
        about: "Libraries",
        configured: "~/rml/libs".into(),
        effective: "/tmp/libs".into(),
        default: "~/rml/libs".into(),
        overridden: true,
        exists: true,
        writable: true,
    };
    app.on_reply(Reply::Settings(n, Ok(vec![row])));
    // What a flag gave is kept only when asked
    press(&mut app, KeyCode::Char('w'));
    assert!(matches!(
        &press(&mut app, KeyCode::Char('y'))[..],
        [Effect::SetPath("libs_path", Some(v))] if v == "/tmp/libs"
    ));
    app.on_reply(Reply::JobDone(Ok(String::new())));
    press(&mut app, KeyCode::Char('e'));
    app.on_paste("2");
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    let Overlay::Confirm { lines, .. } = &app.overlay else {
        panic!();
    };
    assert!(lines.lines.join(" ").contains("moved"), "{lines:?}");
    assert!(matches!(
        &press(&mut app, KeyCode::Char('y'))[..],
        [Effect::SetPath("libs_path", Some(_))]
    ));
}

#[cfg(feature = "resman-worlds")]
#[test]
fn a_world_is_backed_up_and_restored_after_a_yes() {
    let mut app = app();
    press(&mut app, KeyCode::Char('2'));
    let effects = press(&mut app, KeyCode::Left);
    let [Effect::LoadContent(n, _, ContentKind::Worlds)] = effects[..] else {
        panic!("{effects:?}");
    };
    let world = ContentRow {
        file: "home".into(),
        path: "/games/fun/saves/home".into(),
        enabled: true,
        ..Default::default()
    };
    app.on_reply(Reply::Content(n, Ok(vec![world])));
    let effects = press(&mut app, KeyCode::Char('r'));
    let [Effect::LoadBackups(n, ref dir, _)] = effects[..] else {
        panic!("{effects:?}");
    };
    let rows = vec![BackupRow {
        id: "b1".into(),
        label: "b1".into(),
    }];
    app.on_reply(Reply::Backups(n, Ok((dir.clone(), "home".into(), rows))));
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert!(matches!(
        &press(&mut app, KeyCode::Char('y'))[..],
        [Effect::RestoreWorld { world, backup, .. }] if world == "home" && backup == "b1"
    ));
    app.on_reply(Reply::JobDone(Ok(String::new())));
    assert!(matches!(
        &press(&mut app, KeyCode::Char('b'))[..],
        [Effect::BackupWorld(_, w)] if w == "home"
    ));
}
