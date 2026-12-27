use super::draw::text;
use super::*;
use crate::tui::form::{Context, Form};

pub fn with_files(kind: &str) -> App {
    let mut app = with_hits(kind);
    let effects = press(&mut app, KeyCode::Char('c'));
    let [Effect::Search(n, request)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(
        (request.site, request.kind.as_str()),
        (Site::CurseForge, kind)
    );
    let hits = ["11", "12"].map(|id| Hit {
        site: Site::CurseForge,
        ..hit(id, kind)
    });
    app.on_reply(Reply::Search(*n, Ok((hits.to_vec(), 30_000))));
    app
}

pub fn with_plan() -> App {
    let mut app = with_files("mod");
    let page = "https://www.curseforge.com/minecraft/mc-mods/some-mod/files/1234567";
    app.overlay = Overlay::Plan(PlanView {
        page: Page::new(
            "Install mod",
            vec![format!("browser  some-mod.jar: {page}")],
        ),
        empty: true,
        again: Some(PlanRequest {
            instance: "fun".into(),
            what: Planned::Install(vec![(11, Some(2))]),
            downloads: false,
        }),
        ..PlanView::default()
    });
    app
}

fn choose(app: &mut App) {
    let effects = press(app, KeyCode::Char('i'));
    let [Effect::Releases(n, hit, ..)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(hit.site, Site::CurseForge);
    let row = ReleaseRow {
        id: "2".into(),
        number: "v2".into(),
        channel: "release".into(),
        ..ReleaseRow::default()
    };
    app.on_reply(Reply::Releases(*n, Ok((hit.clone(), vec![row]))));
}

fn args(effects: &[Effect]) -> Vec<String> {
    let [Effect::Exec(command)] = effects else {
        panic!("{effects:?}");
    };
    let words = command.args.iter();
    words.map(|w| w.to_string_lossy().into_owned()).collect()
}

#[test]
fn a_key_changes_the_site_and_fits_the_search_again() {
    let mut app = with_files("mod");
    let filters = &app.search.filters;
    assert_eq!(filters.game_version, "1.21.1");
    assert_eq!(filters.loader, "fabric");
    // CurseForge shows only the first ten thousand
    assert_eq!(app.search.pages(), 200);
    let shown = text(&mut app, 100, 24);
    assert!(
        shown.contains("CurseForge") && shown.contains("Project 11"),
        "{shown}"
    );
    assert_eq!(app.context().curseforge_project.as_deref(), Some("11"));
    assert_eq!(app.context().project, None);

    press(&mut app, KeyCode::Char('s'));
    press(&mut app, KeyCode::Char('s'));
    assert_eq!(app.search.filters.index, "downloads");
    press(&mut app, KeyCode::Char('f'));
    let Overlay::Filters(form) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    assert_eq!(form.spec.title(), "curseforge search");
    let effects = press(&mut app, KeyCode::Enter);
    let [Effect::Search(_, request)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(request.site, Site::CurseForge);
    assert_eq!(request.index, "downloads");
    let effects = press(&mut app, KeyCode::Char('x'));
    assert!(matches!(&effects[..], [Effect::Search(_, r)] if r.site == Site::CurseForge));

    let effects = press(&mut app, KeyCode::Char('c'));
    let [Effect::Search(_, request)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!((request.site, request.index.as_str()), (Site::Modrinth, ""));
}

#[test]
fn several_versions_loaders_and_categories_are_searched_for_at_once() {
    let mut app = with_files("modpack");
    let search = |app: &mut App, typed_in: &[(&str, &str)]| {
        press(app, KeyCode::Char('f'));
        for (id, more) in typed_in {
            let Overlay::Filters(form) = &mut app.overlay else {
                panic!("{:?}", app.overlay);
            };
            form.at = form.position(id).unwrap();
            typed(app, more);
        }
        match &press(app, KeyCode::Enter)[..] {
            [Effect::Search(_, request)] => request.clone(),
            effects => panic!("{effects:?} {:?}", app.overlay),
        }
    };
    let more = [
        ("game_version", " 1.21 1.20.1"),
        ("loader", "quilt fabric"),
        ("category", "420 421"),
    ];
    let request = search(&mut app, &more);
    assert_eq!(request.game_version, "1.21.1 1.21 1.20.1");
    assert_eq!(request.loader, "quilt fabric");
    assert_eq!(request.category, "420 421");
    assert_eq!(search(&mut app, &[]), request);
}

#[test]
fn a_version_with_spaces_is_one() {
    use crate::tui::tasks::versions;
    assert_eq!(versions(""), [""; 0]);
    assert_eq!(versions("1.21.1 1.21"), ["1.21.1", "1.21"]);
    assert_eq!(versions("1.14 Pre-Release 1"), ["1.14 Pre-Release 1"]);
}

#[test]
fn projects_are_asked_from_their_site() {
    let mut app = with_files("mod");
    let effects = press(&mut app, KeyCode::Enter);
    let [Effect::CurseforgeProject(n, id)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(id, "11");
    let view = ProjectView {
        hit: Hit {
            site: Site::CurseForge,
            ..hit("11", "mod")
        },
        ..ProjectView::default()
    };
    app.on_reply(Reply::Project(*n, Ok(Box::new(view))));
    press(&mut app, KeyCode::Char('v'));
    let Overlay::Form(form) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    assert_eq!(form.spec.title(), "curseforge files");
    assert_eq!(form.value("id_or_slug").as_deref(), Some("11"));
}

#[test]
fn files_are_installed_by_their_type_and_the_target() {
    let mut app = with_files("mod");
    choose(&mut app);
    let effects = press(&mut app, KeyCode::Enter);
    let [Effect::PlanCurseforge(_, request)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(request.instance, "fun");
    assert_eq!(request.what, Planned::Install(vec![(11, Some(2))]));
    assert!(!request.downloads);

    let mut app = with_files("resourcepack");
    choose(&mut app);
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    let run = args(&press(&mut app, KeyCode::Char('y')));
    assert_eq!(run[..3], ["curseforge", "install", "--file=2"], "{run:?}");
    assert_eq!(run.last().unwrap(), "11");
    assert!(crate::tui::form::check(&run.iter().map(Into::into).collect::<Vec<_>>()).is_ok());

    let mut app = with_files("modpack");
    choose(&mut app);
    press(&mut app, KeyCode::Enter);
    let run = args(&press(&mut app, KeyCode::Char('y')));
    assert_eq!(
        run,
        [
            "instance",
            "install",
            "--curseforge",
            "--version=2",
            "--",
            "11"
        ]
    );
    assert!(crate::tui::form::check(&run.iter().map(Into::into).collect::<Vec<_>>()).is_ok());

    let mut app = with_files("datapack");
    assert!(press(&mut app, KeyCode::Char('i')).is_empty());
    let Overlay::Form(form) = &app.overlay else {
        panic!("{:?}", app.overlay);
    };
    assert_eq!(form.value("targets").as_deref(), Some("11"));
}

#[test]
fn a_plan_looks_for_the_files_of_a_browser_when_asked() {
    let mut app = with_plan();
    let shown = text(&mut app, 100, 24);
    assert!(shown.contains("look in the downloads"), "{shown}");
    let effects = press(&mut app, KeyCode::Char('D'));
    let [Effect::PlanCurseforge(_, request)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert!(request.downloads);
    assert_eq!(request.what, Planned::Install(vec![(11, Some(2))]));

    let mut app = with_files("mod");
    app.overlay = Overlay::Plan(PlanView::default());
    assert!(press(&mut app, KeyCode::Char('D')).is_empty());
    assert!(matches!(app.overlay, Overlay::Plan(_)));
}

#[test]
fn several_dependencies_make_one_plan() {
    let mut app = with_files("mod");
    let effects = press(&mut app, KeyCode::Char('d'));
    let [Effect::Dependencies(n, request)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(request.project.site, Site::CurseForge);
    let row = |id: &str| DependencyRow {
        hit: Hit {
            site: Site::CurseForge,
            ..hit(id, "mod")
        },
        kind: "optional".into(),
        installed: false,
    };
    let rows = vec![row("21"), row("22")];
    app.on_reply(Reply::Dependencies(*n, Ok(("x".into(), rows))));
    press(&mut app, KeyCode::Char('o'));
    let effects = press(&mut app, KeyCode::Char('i'));
    let [Effect::PlanCurseforge(_, request)] = &effects[..] else {
        panic!("{effects:?}");
    };
    let wanted = vec![(21, None), (22, None)];
    assert_eq!(request.what, Planned::Install(wanted));
}

#[test]
fn dependencies_that_come_after_the_site_changed_are_of_their_own_site() {
    for (site, turns) in [(Site::CurseForge, 1), (Site::Modrinth, 2)] {
        let mut app = with_files("mod");
        for _ in 1..turns {
            press(&mut app, KeyCode::Char('c'));
        }
        let asked = Hit {
            site,
            ..hit("11", "mod")
        };
        app.search.results = List::of(vec![asked.clone()]);
        let effects = press(&mut app, KeyCode::Char('d'));
        let [Effect::Dependencies(n, _)] = &effects[..] else {
            panic!("{effects:?}");
        };
        press(&mut app, KeyCode::Char('c'));
        assert_ne!(app.search.filters.site, site);
        let row = DependencyRow {
            hit: asked,
            kind: "optional".into(),
            installed: false,
        };
        app.on_reply(Reply::Dependencies(*n, Ok(("x".into(), vec![row]))));
        press(&mut app, KeyCode::Char('o'));
        let effects = press(&mut app, KeyCode::Char('i'));
        match (site, &effects[..]) {
            (Site::Modrinth, [Effect::PlanInstalls(..)]) => {}
            (Site::CurseForge, [Effect::PlanCurseforge(..)]) => {}
            _ => panic!("{site:?} {effects:?}"),
        }
    }
}

#[test]
fn the_forms_take_the_project_and_the_instance() {
    let context = Context {
        instance: Some("fun".into()),
        game_dir: Some("/games/fun".into()),
        version: Some("1.21.1".into()),
        loader: Some("quilt".into()),
        curseforge_project: Some("11".into()),
        ..Context::default()
    };
    let mut form = Form::of("curseforge install").unwrap();
    form.prefill(&context);
    assert_eq!(form.value("targets").as_deref(), Some("11"));
    let line = form.preview();
    assert!(line.contains("--loader=quilt --loader=fabric"), "{line}");
    let mut form = Form::of("curseforge install").unwrap();
    form.set("instance", "fun");
    form.prefill(&context);
    form.set("downloads", "");
    let command = form.build().unwrap();
    assert!(command.terminal);
    let words: Vec<_> = command.args.iter().map(|w| w.to_str().unwrap()).collect();
    assert_eq!(
        words,
        [
            "curseforge",
            "install",
            "--instance=fun",
            "--downloads",
            "--",
            "11"
        ]
    );
}
