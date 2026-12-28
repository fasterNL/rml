mod curseforge;
#[cfg(feature = "discord")]
mod discord;
mod draw;
mod forms;
#[cfg(feature = "server")]
mod hosting;
mod images;
mod keys;
mod work;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::app::*;

fn press(app: &mut App, code: KeyCode) -> Vec<Effect> {
    app.on_key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn typed(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

fn target(kind: TargetKind, name: &str, loader: Option<&'static str>) -> LibraryRow {
    LibraryRow {
        settings: Vec::new(),
        target: Target {
            kind,
            name: name.into(),
            dir: format!("/games/{name}").into(),
            version: Some("1.21.1".into()),
            loader,
            saved: kind == TargetKind::Instance,
        },
        details: vec![
            ("Minecraft", "1.21.1".into()),
            ("Playtime", "3h 12m (14 launches)".into()),
            ("Folder", format!("/games/{name}")),
        ],
        ..Default::default()
    }
}

/// An app that listed the instances `fun` (Fabric) and `plain`, a game
/// directory and an installed version.
fn app() -> App {
    let mut app = App::default();
    app.start(Start::default());
    let mut fun = target(TargetKind::Instance, "fun", Some("fabric"));
    fun.pack = "Fabulously Optimized 6.1".into();
    fun.played = "3h 12m".into();
    let rows = vec![
        fun,
        target(TargetKind::Instance, "plain", None),
        target(TargetKind::Directory, "~/.minecraft", None),
        target(TargetKind::Version, "1.21.1", None),
    ];
    list(&mut app, rows);
    app
}

/// Lists these on the library screen.
fn list(app: &mut App, rows: Vec<LibraryRow>) {
    let asked = press(app, KeyCode::Char('R'));
    let Effect::LoadLibrary(n) = asked[0] else {
        panic!("{asked:?}");
    };
    app.on_reply(Reply::Library(n, Ok(rows)));
}

fn with_mods() -> App {
    let mut app = app();
    let effects = press(&mut app, KeyCode::Char('2'));
    let [Effect::LoadContent(n, ref of, ContentKind::Mods)] = effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(of.name, "fun");
    let sodium = ContentRow {
        path: "/games/fun/mods/sodium.jar".into(),
        file: "sodium.jar".into(),
        name: "Sodium".into(),
        version: "0.6.13".into(),
        about: "The fastest and most compatible rendering optimization mod".into(),
        enabled: true,
        badges: vec!["fabric".into()],
        details: vec![("File", "sodium.jar".into()), ("Size", "1.2 MiB".into())],
        icon: None,
        server: None,
    };
    let zoom = ContentRow {
        path: "/games/fun/mods/zoom.jar.disabled".into(),
        file: "zoom.jar".into(),
        ..Default::default()
    };
    app.on_reply(Reply::Content(n, Ok(vec![sodium, zoom])));
    app
}

fn hit(id: &str, kind: &str) -> Hit {
    Hit {
        site: Site::Modrinth,
        id: id.into(),
        kind: kind.into(),
        title: format!("Project {id}"),
        author: "someone".into(),
        description: "A thing that makes the game better in many ways".into(),
        categories: vec!["optimization".into()],
        downloads: 45_200_000,
        follows: 21_300,
        updated: "2026-12-01".into(),
        icon: None,
    }
}

/// On Modrinth with results of this kind.
fn with_hits(kind: &str) -> App {
    let mut app = app();
    press(&mut app, KeyCode::Char('3'));
    app.search.filters.kind = kind.into();
    typed(&mut app, "x");
    let effects = press(&mut app, KeyCode::Enter);
    let Some(Effect::Search(n, _)) = effects.first() else {
        panic!("{effects:?}");
    };
    let hits = vec![hit("AAA", kind), hit("BBB", kind)];
    app.on_reply(Reply::Search(*n, Ok((hits, 240))));
    app
}

/// The versions screen with the releases of a loader for 1.21.1.
#[cfg(any(feature = "quilt", feature = "forge"))]
fn loader_tab(tab: VersionTab, releases: [&str; 2]) -> App {
    let mut app = app();
    press(&mut app, KeyCode::Char('4'));
    app.versions.game = List::of(vec![VersionRow {
        id: "1.21.1".into(),
        kind: "release".into(),
        installed: true,
        ..Default::default()
    }]);
    let mut effects = Vec::new();
    while app.versions.tab != tab {
        effects = press(&mut app, KeyCode::Char('l'));
    }
    let [Effect::LoadLoaders(n, loader, version, _)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(Some(*loader), tab.loader());
    assert_eq!(version, "1.21.1");
    let row = |version: &str, installed| LoaderRow {
        version: version.into(),
        installed,
    };
    let rows = vec![row(releases[0], false), row(releases[1], true)];
    app.on_reply(Reply::Loaders(*n, Ok(rows)));
    app
}

#[cfg(feature = "quilt")]
fn quilt_tab() -> App {
    loader_tab(VersionTab::Quilt, ["0.29.2", "0.29.1"])
}

#[cfg(feature = "forge")]
fn forge_tab() -> App {
    loader_tab(VersionTab::Forge, ["52.1.0", "52.0.9"])
}
