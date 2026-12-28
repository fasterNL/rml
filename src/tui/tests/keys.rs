use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rmlib::extra::instances::UpgradeKind;

use super::super::form::Value;
use super::super::suggest::{Ask, Candidate};
use super::*;

fn args(effects: &[Effect]) -> Vec<String> {
    let (Effect::Terminal(run, _) | Effect::Exec(run)) = &effects[0] else {
        panic!("{effects:?}");
    };
    let text = |a: &std::ffi::OsString| a.to_string_lossy().into_owned();
    run.args.iter().map(text).collect()
}

/// What a key runs in the terminal, which is closed again.
fn played(app: &mut App, key: char) -> Vec<String> {
    let run = args(&press(app, KeyCode::Char(key)));
    app.on_reply(Reply::Returned(Ok("exited".into())));
    app.overlay = Overlay::None;
    run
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
    let run = played(&mut app, 'P');
    assert_eq!(run, ["run", "--offline", "--instance-name=fun"]);
    app.offline = true;
    let run = played(&mut app, 'p');
    assert!(run.contains(&"--offline".to_string()));
    app.offline = false;

    // Nothing says what to run in a bare directory: the form asks
    directory(&mut app);
    assert!(press(&mut app, KeyCode::Char('p')).is_empty());
    assert!(matches!(app.overlay, Overlay::Form(_)));
    press(&mut app, KeyCode::Esc);

    app.library
        .select_where(|r| r.target.kind == TargetKind::Version);
    let run = played(&mut app, 'p');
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
    // A name and a version are missing
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    typed(&mut app, "new one");
    press(&mut app, KeyCode::Down);
    typed(&mut app, "1.21.1");
    let run = args(&press(&mut app, KeyCode::Enter));
    assert_eq!(run, ["instance", "create", "--version=1.21.1", "new one"]);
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
    let [Effect::PlanUpgrade(n, _, UpgradeKind::Mods)] = effects[..] else {
        panic!("{effects:?}");
    };
    n
}

#[cfg(all(feature = "resman-resourcepacks", feature = "resman-shaders"))]
#[test]
fn packs_and_shaders_of_an_instance_have_upgrades_too() {
    let mut app = with_mods();
    for wanted in [UpgradeKind::ResourcePacks, UpgradeKind::Shaders] {
        press(&mut app, KeyCode::Right);
        // Also before they are listed
        let effects = press(&mut app, KeyCode::Char('u'));
        let [Effect::PlanUpgrade(n, ref name, kind)] = effects[..] else {
            panic!("{effects:?}");
        };
        assert_eq!((name.as_str(), kind), ("fun", wanted));
        app.on_reply(Reply::Plan(n, Ok(PlanView::default())));
        assert!(matches!(
            press(&mut app, KeyCode::Char('y'))[..],
            [Effect::Apply(_)]
        ));
        app.on_reply(Reply::JobDone(Ok(String::new())));
    }

    // A game directory has no plan
    let mut app = self::app();
    list(
        &mut app,
        vec![target(TargetKind::Directory, "~/.minecraft", None)],
    );
    press(&mut app, KeyCode::Char('2'));
    press(&mut app, KeyCode::Right);
    assert!(press(&mut app, KeyCode::Char('u')).is_empty());
    let Overlay::Form(form) = &app.overlay else {
        panic!("no form");
    };
    assert!(form.preview().contains("resman resourcepacks update"));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Right);
    assert!(press(&mut app, KeyCode::Char('u')).is_empty());
    assert!(app.status.text.contains("of an instance"));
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
fn problems_found_while_applying_are_shown() {
    let mut app = with_mods();
    let n = plan_request(&mut app);
    app.on_reply(Reply::Plan(n, Ok(PlanView::default())));
    press(&mut app, KeyCode::Char('y'));
    let blocked = PlanView {
        blocked: true,
        ..Default::default()
    };
    app.on_reply(Reply::Blocked(blocked));
    app.on_reply(Reply::JobDone(Err("nothing was changed".into())));
    assert!(matches!(&app.overlay, Overlay::Plan(view) if view.blocked));
    assert!(press(&mut app, KeyCode::Char('y')).is_empty());
}

/// Asks to install the selected project and answers with three versions.
fn choose(app: &mut App, game: &str, loader: &str) {
    let effects = press(app, KeyCode::Char('i'));
    let [Effect::Releases(n, hit, g, l)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!([g.as_str(), l.as_str()], [game, loader]);
    let row = |id: &str, channel: &str| ReleaseRow {
        id: id.into(),
        number: id.into(),
        channel: channel.into(),
        ..ReleaseRow::default()
    };
    let rows = vec![
        row("v3", "beta"),
        row("v2", "release"),
        row("v1", "release"),
    ];
    app.on_reply(Reply::Releases(*n, Ok((hit.clone(), rows))));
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
    // The newest release is offered first, and any other can be taken
    choose(&mut app, "1.21.1", "fabric");
    let Overlay::Releases { list, .. } = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    assert_eq!(list.current().unwrap().id, "v2");
    press(&mut app, KeyCode::Down);
    let effects = press(&mut app, KeyCode::Enter);
    let [Effect::PlanInstall(_, instance, project, version)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!([instance, project, version], ["fun", "AAA", "v1"]);

    let mut app = with_hits("mod");
    directory(&mut app);
    // No loader is known: the form asks
    choose(&mut app, "1.21.1", "");
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert!(matches!(app.overlay, Overlay::Form(_)));

    let mut app = with_hits("resourcepack");
    directory(&mut app);
    choose(&mut app, "1.21.1", "");
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    let run = args(&press(&mut app, KeyCode::Char('y')));
    assert_eq!(run[..2], ["modrinth", "install-version"], "{run:?}");
    assert_eq!(run.last().unwrap(), "v2");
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
    let [Effect::LoadSettings(n), Effect::LoadSizes(_)] = effects[..] else {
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

#[cfg(feature = "resman-screenshots")]
#[test]
fn screenshots_are_opened_and_deleted_after_a_yes() {
    let mut app = app();
    press(&mut app, KeyCode::Char('2'));
    let effects = press(&mut app, KeyCode::Left);
    let [Effect::LoadContent(n, _, ContentKind::Screenshots)] = effects[..] else {
        panic!("{effects:?}");
    };
    let shot = ContentRow {
        file: "a.png".into(),
        name: "a.png".into(),
        path: "/games/fun/screenshots/a.png".into(),
        enabled: true,
        ..Default::default()
    };
    app.on_reply(Reply::Content(n, Ok(vec![shot])));
    for (key, message) in [
        (' ', "cannot be disabled"),
        ('u', "no upgrades"),
        ('i', "not on Modrinth"),
    ] {
        assert!(press(&mut app, KeyCode::Char(key)).is_empty());
        assert_eq!(app.screen, Screen::Content);
        assert!(app.status.text.contains(message), "{}", app.status.text);
    }
    assert!(matches!(
        &press(&mut app, KeyCode::Enter)[..],
        [Effect::OpenPicture(path)] if path.ends_with("a.png")
    ));
    assert!(press(&mut app, KeyCode::Char('d')).is_empty());
    assert!(press(&mut app, KeyCode::Char('n')).is_empty());
    assert!(press(&mut app, KeyCode::Char('d')).is_empty());
    assert!(matches!(
        &press(&mut app, KeyCode::Char('y'))[..],
        [Effect::DeleteScreenshot(_, name)] if name == "a.png"
    ));
}

#[cfg(feature = "resman-servers")]
#[test]
fn servers_are_joined_added_and_removed_after_a_yes() {
    let mut app = app();
    press(&mut app, KeyCode::Char('2'));
    let mut request = None;
    while request.is_none() {
        if let [Effect::LoadContent(n, _, ContentKind::Servers)] =
            press(&mut app, KeyCode::Right)[..]
        {
            request = Some(n);
        }
    }
    let server = ServerRow {
        index: 1,
        name: "Friends".into(),
        address: "a.example:25566".into(),
    };
    let row = ContentRow {
        name: "Friends".into(),
        enabled: true,
        server: Some(server.clone()),
        ..Default::default()
    };
    app.on_reply(Reply::Content(request.unwrap(), Ok(vec![row])));
    for (key, message) in [
        (' ', "cannot be disabled"),
        ('u', "no upgrades"),
        ('i', "not on Modrinth"),
        ('P', "p joins"),
    ] {
        assert!(press(&mut app, KeyCode::Char(key)).is_empty());
        assert_eq!(app.screen, Screen::Content);
        assert!(app.status.text.contains(message), "{}", app.status.text);
    }
    assert!(press(&mut app, KeyCode::Char('d')).is_empty());
    assert!(matches!(
        &press(&mut app, KeyCode::Char('y'))[..],
        [Effect::RemoveServer(_, removed)] if *removed == server
    ));
    app.on_reply(Reply::JobDone(Ok("removed".into())));

    press(&mut app, KeyCode::Char('n'));
    let Overlay::Form(form) = &app.overlay else {
        panic!("no form");
    };
    assert!(form.preview().contains("resman servers add"));
    press(&mut app, KeyCode::Esc);

    let effects = press(&mut app, KeyCode::Char('p'));
    let [Effect::Terminal(invocation, _)] = &effects[..] else {
        panic!("{effects:?}");
    };
    let joined = std::ffi::OsString::from("--server=a.example:25566");
    assert!(invocation.args.contains(&joined));
}

/// Goes to a field of the open form and answers what it asks.
fn offered(app: &mut App, id: &str, found: &[(&str, &str)]) -> Ask {
    let Overlay::Form(form) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    for _ in form.at..form.position(id).unwrap() {
        press(app, KeyCode::Down);
    }
    let Some(Effect::Suggest(n, ask)) = app.suggest() else {
        panic!("{id} asks for nothing");
    };
    assert!(app.suggest().is_none(), "asked twice");
    let found = found.iter().map(|(v, help)| Candidate::new(*v, *help));
    app.on_reply(Reply::Suggested(n, found.collect()));
    *ask
}

fn suggested(app: &App) -> (Vec<String>, String) {
    let Overlay::Form(form) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    let found = form.suggestions().0.into_iter().map(|c| c.value).collect();
    let (Value::Text(input) | Value::Optional(_, input)) = &form.values[form.at] else {
        panic!("not a text");
    };
    (found, input.text().to_string())
}

#[test]
fn a_new_instance_is_offered_what_fits() {
    let mut app = app();
    press(&mut app, KeyCode::Char('n'));
    let versions = [("26.4.1", "installed"), ("26.3", "release"), ("1.21.1", "")];
    offered(&mut app, "version_id", &versions);
    assert_eq!(suggested(&app).0, ["26.4.1", "26.3", "1.21.1"]);
    typed(&mut app, "26");
    assert!(app.suggest().is_none(), "typing needs no other list");
    assert_eq!(suggested(&app).0, ["26.4.1", "26.3"]);
    for (key, text) in [
        (KeyCode::Tab, "26.4.1"),
        (KeyCode::Tab, "26.3"),
        // After the last is what was typed
        (KeyCode::Tab, "26"),
        (KeyCode::BackTab, "26.3"),
        (KeyCode::BackTab, "26.4.1"),
    ] {
        press(&mut app, key);
        assert_eq!(suggested(&app).1, text);
    }

    // An account of Ely.by turns Ely.by on, another one off
    let accounts = [("Alex", "Microsoft"), ("Steve", crate::tui::suggest::ELY)];
    offered(&mut app, "profile", &accounts);
    let ely = |app: &App| match &app.overlay {
        Overlay::Form(form) => form.flag("ely"),
        _ => false,
    };
    press(&mut app, KeyCode::BackTab);
    assert_eq!(suggested(&app).1, "Steve");
    assert_eq!(ely(&app), cfg!(feature = "ely"));
    press(&mut app, KeyCode::BackTab);
    assert!(suggested(&app).1 == "Alex" && !ely(&app));

    // Several words: only the last one is replaced
    offered(&mut app, "jvm_args", &[("-XX:+UseZGC", ""), ("-Xss4M", "")]);
    typed(&mut app, "-Da=b -Xs");
    press(&mut app, KeyCode::Tab);
    assert_eq!(suggested(&app).1, "-Da=b -Xss4M");
}

#[cfg(feature = "fabric")]
#[test]
fn loaders_are_offered_for_the_version() {
    let mut app = app();
    press(&mut app, KeyCode::Char('n'));
    press(&mut app, KeyCode::Down);
    typed(&mut app, "1.21.1");
    let ask = offered(&mut app, "fabric", &[("latest", ""), ("0.20.1", "")]);
    assert_eq!(ask.about, "1.21.1");
    press(&mut app, KeyCode::Tab);
    press(&mut app, KeyCode::Tab);
    assert_eq!(suggested(&app).1, "0.20.1");
}

#[cfg(feature = "quilt")]
#[test]
fn quilt_loaders_are_installed_from_their_tab() {
    let mut app = quilt_tab();
    let effects = press(&mut app, KeyCode::Char('i'));
    let wanted = ["modloaders", "quilt", "install", "1.21.1", "0.29.2"];
    assert_eq!(args(&effects), wanted);
}

#[cfg(feature = "forge")]
#[test]
fn forge_is_installed_from_its_tab() {
    let mut app = forge_tab();
    let effects = press(&mut app, KeyCode::Char('i'));
    let wanted = ["modloaders", "forge", "install", "1.21.1", "52.1.0"];
    assert_eq!(args(&effects), wanted);
}

#[cfg(feature = "quilt")]
#[test]
fn a_quilt_instance_searches_for_fabric_mods_too() {
    let mut app = App::default();
    app.start(Start::default());
    list(
        &mut app,
        vec![target(TargetKind::Instance, "fun", Some("quilt"))],
    );
    press(&mut app, KeyCode::Char('3'));
    typed(&mut app, "x");
    let effects = press(&mut app, KeyCode::Enter);
    let Some(Effect::Search(_, request)) = effects.first() else {
        panic!("{effects:?}");
    };
    assert_eq!(request.loader, "quilt fabric");
    // The form shows them as separate values
    press(&mut app, KeyCode::Char('f'));
    let Overlay::Filters(form) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    let args = form.build().unwrap().args;
    for word in ["--loader=quilt", "--loader=fabric"] {
        assert!(args.contains(&word.into()), "{args:?}");
    }
    // An argument for one loader gets that of the instance
    let mut form = crate::tui::form::Form::of("modrinth install").unwrap();
    form.set_loaders(&request.loader);
    assert_eq!(form.value("loader").as_deref(), Some("quilt"));
}

#[test]
fn another_page_starts_at_its_top() {
    let row = |name: &str| target(TargetKind::Version, name, None);
    let mut list = List::of(vec![row("a"), row("b"), row("c")]);
    list.select(2);
    list.set(vec![row("c"), row("d")]);
    assert_eq!(list.selected, 0, "the same row stays selected");
    list.select(1);
    list.restart();
    list.set(vec![row("x"), row("d")]);
    assert_eq!(list.selected, 0);
    list.select(1);
    list.set(vec![row("x"), row("y"), row("d")]);
    assert_eq!(list.selected, 2);
}

#[test]
fn optional_dependencies_are_chosen_and_installed_together() {
    let row = |id: &str, kind: &str, installed: bool| DependencyRow {
        hit: hit(id, "mod"),
        kind: kind.into(),
        installed,
    };
    let opened = || {
        let mut app = with_hits("mod");
        let effects = press(&mut app, KeyCode::Char('d'));
        let [Effect::Dependencies(n, request)] = &effects[..] else {
            panic!("{effects:?}");
        };
        assert_eq!(
            (request.game.as_str(), request.loader.as_str()),
            ("1.21.1", "fabric")
        );
        let rows = vec![
            row("lib", "required", false),
            row("map", "optional", false),
            row("menu", "optional", false),
            row("have", "optional", true),
            row("bad", "incompatible", false),
        ];
        app.on_reply(Reply::Dependencies(*n, Ok(("AAA 1".into(), rows))));
        app
    };
    let mut app = opened();
    press(&mut app, KeyCode::Char('o'));
    let effects = press(&mut app, KeyCode::Char('i'));
    let [Effect::PlanInstalls(_, name, ids)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(
        (name.as_str(), &ids[..]),
        ("fun", &["map".to_string(), "menu".into()][..])
    );

    let mut app = opened();
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char(' '));
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Char(' '));
    let effects = press(&mut app, KeyCode::Char('i'));
    assert!(matches!(&effects[..], [Effect::PlanInstalls(_, _, ids)] if ids == &["menu"]));

    // Without a mark it is the selected one, with its versions
    let mut app = opened();
    let effects = press(&mut app, KeyCode::Char('i'));
    assert!(matches!(&effects[..], [Effect::Releases(_, hit, ..)] if hit.id == "lib"));
}

#[cfg(unix)]
#[test]
fn the_game_has_a_terminal_inside_the_interface() {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('P'));
    assert!(
        matches!(&effects[..], [Effect::Terminal(..)]),
        "{effects:?}"
    );
    app.on_reply(Reply::Printed(
        b"\x1b[31mred\x1b[0m plain\r\nName: ".to_vec(),
    ));
    let terminal = app.terminal.as_ref().unwrap();
    let screen = terminal.parser.screen();
    assert_eq!(screen.contents(), "red plain\nName: ");
    assert_eq!(screen.cell(0, 0).unwrap().fgcolor(), vt100::Color::Idx(1));

    // Keys are the program's, those that would quit as well
    let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    for (key, bytes) in [
        (KeyCode::Char('q').into(), &b"q"[..]),
        (KeyCode::Enter.into(), b"\r"),
        (KeyCode::Up.into(), b"\x1b[A"),
        (ctrl_c, b"\x03"),
    ] {
        let effects = app.on_key(key);
        assert!(
            matches!(&effects[..], [Effect::Type(typed)] if typed == bytes),
            "{effects:?}"
        );
    }
    let effects = app.on_paste("a\nb\x1b");
    assert!(matches!(&effects[..], [Effect::Type(typed)] if typed == b"a\rb"));
    assert!(matches!(
        app.resized((100, 40))[..],
        [Effect::Resize((_, 100))]
    ));

    // It goes on behind the other screens, and leaving asks first
    press(&mut app, KeyCode::Esc);
    assert!(matches!(app.overlay, Overlay::None));
    assert!(press(&mut app, KeyCode::Char('P')).is_empty());
    assert!(press(&mut app, KeyCode::Char('q')).is_empty());
    assert!(matches!(app.overlay, Overlay::Confirm { .. }));
    press(&mut app, KeyCode::Char('n'));
    press(&mut app, KeyCode::Char('q'));
    let effects = press(&mut app, KeyCode::Char('y'));
    assert!(matches!(effects[..], [Effect::Quit]));

    press(&mut app, KeyCode::Char('!'));
    assert!(matches!(app.overlay, Overlay::Terminal));
    app.on_reply(Reply::Returned(Ok("fun exited".into())));
    assert!(app.job.is_none() && matches!(app.overlay, Overlay::Terminal));
    press(&mut app, KeyCode::Enter);
    assert!(matches!(
        press(&mut app, KeyCode::Char('q'))[..],
        [Effect::Quit]
    ));
}

#[test]
fn all_filters_are_dropped_and_come_back() {
    let mut app = app();
    let fitting = press(&mut app, KeyCode::Char('3'));
    typed(&mut app, "sodium");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('s'));
    let request = |effects: &[Effect]| match effects {
        [Effect::Search(_, request)] => request.clone(),
        other => panic!("{other:?}"),
    };
    let fitting = request(&fitting);
    assert!(!fitting.game_version.is_empty() && !fitting.loader.is_empty());
    let none = SearchRequest {
        query: "sodium".into(),
        kind: "any".into(),
        page: 1,
        limit: 50,
        ..SearchRequest::default()
    };
    assert_eq!(request(&press(&mut app, KeyCode::Char('x'))), none);
    let again = request(&press(&mut app, KeyCode::Char('x')));
    let expected = SearchRequest {
        query: "sodium".into(),
        ..fitting
    };
    assert_eq!(again, expected);
}

#[cfg(feature = "modrinth")]
#[test]
fn modpack_entries_are_in_the_menu_of_instances_that_have_one() {
    let labels = |app: &App| match &app.overlay {
        Overlay::Menu { list, .. } => list
            .all()
            .iter()
            .map(|item| item.label.clone())
            .collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    let mut app = app();
    press(&mut app, KeyCode::Char('m'));
    assert!(labels(&app).contains(&"Upgrade the modpack".to_string()));
    assert!(labels(&app).contains(&"Repair the modpack".to_string()));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Char('m'));
    assert!(!labels(&app).iter().any(|l| l.ends_with("the modpack")));
}

#[test]
fn offline_and_images_are_switched_on_the_settings_screen() {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('7'));
    let [Effect::LoadSettings(n), Effect::LoadSizes(_)] = effects[..] else {
        panic!("{effects:?}");
    };
    let row = |key, value: &str| SettingRow {
        key,
        about: "Switch",
        configured: value.into(),
        ..SettingRow::default()
    };
    let rows = vec![row("offline", "off"), row("images", "on")];
    app.on_reply(Reply::Settings(n, Ok(rows)));
    assert!(matches!(
        press(&mut app, KeyCode::Enter)[..],
        [Effect::SaveSwitch("offline", true), Effect::Redraw]
    ));
    assert!(app.offline);
    app.on_reply(Reply::JobDone(Ok(String::new())));
    press(&mut app, KeyCode::Down);
    assert!(matches!(
        press(&mut app, KeyCode::Enter)[..],
        [Effect::SaveSwitch("images", false), Effect::Redraw]
    ));
    assert!(!app.images_shown());
}

#[test]
fn flags_win_over_the_stored_switches() {
    let stored = Switches {
        offline: true,
        no_images: false,
    };
    let mut app = App::default();
    app.start(Start {
        stored,
        ..Start::default()
    });
    assert!(app.offline && app.images_shown());
    app.start(Start {
        offline: true,
        no_images: true,
        ..Start::default()
    });
    assert!(app.offline && !app.images_shown());
}

#[test]
fn a_tui_json_without_the_switches_leaves_them_off() {
    use super::super::tasks::settings::switches_of;
    let old = serde_json::json!({"theme": "Meadow", "directories": []});
    assert_eq!(switches_of(&old), Switches::default());
    let new = serde_json::json!({"offline": true, "no_images": true});
    assert!(switches_of(&new).offline && switches_of(&new).no_images);
}

#[test]
fn keys_of_content_files_and_of_the_java_of_a_version() {
    let mut app = with_mods();
    press(&mut app, KeyCode::Char('a'));
    let Overlay::Form(form) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    assert_eq!(form.spec.title(), "resman mods add");
    assert_eq!(form.value("instance_name").as_deref(), Some("fun"));
    assert_eq!(form.value("game_path"), None);
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('4'));
    let version = VersionRow {
        id: "1.21.1".into(),
        kind: "release".into(),
        installed: true,
        ..VersionRow::default()
    };
    app.versions.take(vec![version], None);
    let effects = press(&mut app, KeyCode::Char('J'));
    let [Effect::LoadJavaNeeded(ref id)] = effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(id, "1.21.1");
    app.on_reply(Reply::JavaNeeded(id.clone(), Ok(21)));
    assert_eq!(app.versions.needed["1.21.1"], Some(Ok(21)));
}

#[test]
fn accounts_are_made_default_added_and_removed() {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('5'));
    let [Effect::LoadAccounts(n)] = effects[..] else {
        panic!("{effects:?}");
    };
    let row = |provider, name: &str| AccountRow {
        provider,
        name: name.into(),
        ..AccountRow::default()
    };
    let rows = vec![row("ms", "Steve"), row("offline", "Guest")];
    app.on_reply(Reply::Accounts(n, Ok(rows)));
    let effects = press(&mut app, KeyCode::Char('s'));
    assert_eq!(
        args(&effects),
        ["profiles", "set-default", "--provider=ms", "--", "Steve"]
    );
    app.on_reply(Reply::Exited(Ok("done".into())));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Down);
    let effects = press(&mut app, KeyCode::Char('s'));
    assert_eq!(
        args(&effects),
        ["profiles", "set-default", "--offline", "--", "Guest"]
    );
    app.on_reply(Reply::Exited(Ok("done".into())));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('d'));
    let effects = press(&mut app, KeyCode::Char('y'));
    assert_eq!(
        args(&effects),
        ["profiles", "remove-offline", "--", "Guest"]
    );
    #[cfg(feature = "ely")]
    {
        app.on_reply(Reply::Exited(Ok("done".into())));
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('u'));
        let effects = press(&mut app, KeyCode::Char('y'));
        assert!(args(&effects).contains(&"--unset=ely".to_string()));
    }
}

#[test]
fn sizes_are_counted_until_the_settings_are_left() {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('7'));
    let [Effect::LoadSettings(_), Effect::LoadSizes(n)] = effects[..] else {
        panic!("{effects:?}");
    };
    assert!(app.counting);
    let size = rmlib::core::dir_size::DirSize::default();
    app.on_reply(Reply::Size(n, Ok(("assets_path", size))));
    assert_eq!(app.sizes.len(), 1);
    let effects = press(&mut app, KeyCode::Char('1'));
    assert!(
        effects.iter().any(|e| matches!(e, Effect::CancelSizes)),
        "{effects:?}"
    );
    // What comes late is not shown
    app.on_reply(Reply::Size(n, Ok(("libs_path", size))));
    assert_eq!(app.sizes.len(), 1);
}
