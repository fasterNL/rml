use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Color;

use super::super::background::BackgroundEffect;
use super::super::images::{Images, Source};
use super::super::suggest::Candidate;
use super::super::ui::{Colors, Theme, cut_text, draw, wrap_text};
use super::*;

pub(super) fn frame(app: &mut App, width: u16, height: u16, colors: Colors) -> Buffer {
    app.size = (width, height);
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let images = Images::none();
    terminal
        .draw(|frame| draw(frame, app, Theme::new(colors), &images))
        .unwrap();
    terminal.backend().buffer().clone()
}

pub(super) fn text(app: &mut App, width: u16, height: u16) -> String {
    frame(app, width, height, Colors::True)
        .content()
        .chunks(usize::from(width).max(1))
        .map(|row| row.iter().map(|c| c.symbol()).collect::<String>() + "\n")
        .collect()
}

/// Opens a screen and answers its first question.
fn opened(key: char, answer: impl Fn(&Effect) -> Option<Reply>) -> App {
    let mut app = app();
    for effect in press(&mut app, KeyCode::Char(key)) {
        if let Some(reply) = answer(&effect) {
            app.on_reply(reply);
        }
    }
    app
}

fn versions() -> App {
    opened('4', |effect| {
        let Effect::LoadVersions(n, _) = effect else {
            return None;
        };
        let row = |id: &str, installed| VersionRow {
            id: id.into(),
            kind: "release".into(),
            date: "2026-06-13".into(),
            installed,
            loaders: Vec::new(),
        };
        let rows = vec![row("1.21.1", true), row("1.21", false)];
        Some(Reply::Versions(*n, Ok((rows, None))))
    })
}

fn accounts() -> App {
    opened('5', |effect| {
        let Effect::LoadAccounts(n) = effect else {
            return None;
        };
        let row = |provider, name: &str| AccountRow {
            provider,
            name: name.into(),
            uuid: "0123456789abcdef0123456789abcdef".into(),
            license: Some(true),
            open: false,
            icon: None,
            default: name == "Alex",
        };
        let rows = vec![row("ms", "Steve"), row("ely", "Alex")];
        Some(Reply::Accounts(*n, Ok(rows)))
    })
}

#[cfg(feature = "ely")]
fn site(row: Option<SiteRow>) -> App {
    let mut app = accounts();
    for effect in app.on_key(KeyCode::Right.into()) {
        if let Effect::LoadSite(n, _) = effect {
            app.on_reply(Reply::Site(n, Ok(row.clone())));
        }
    }
    app
}

#[test]
fn an_open_login_is_marked() {
    let row = |open| AccountRow {
        provider: "ms",
        name: "Steve".into(),
        open,
        ..AccountRow::default()
    };
    let drawn = |open, width| {
        let mut app = opened('5', |effect| match effect {
            Effect::LoadAccounts(n) => Some(Reply::Accounts(*n, Ok(vec![row(open)]))),
            _ => None,
        });
        text(&mut app, width, 30)
    };
    let (open, closed) = (drawn(true, 120), drawn(false, 120));
    assert!(open.contains("not encrypted"), "{open}");
    assert!(open.contains("anyone who copies"), "{open}");
    assert!(!closed.contains("encrypted"), "{closed}");
    let narrow = drawn(true, 60);
    assert!(narrow.contains("not encrypted"), "{narrow}");
}

#[cfg(feature = "ely")]
#[test]
fn an_open_login_of_the_site_is_marked() {
    let row = |open| SiteRow {
        nickname: "Alex".into(),
        open,
        ..SiteRow::default()
    };
    let open = text(&mut site(Some(row(true))), 120, 30);
    assert!(open.contains("not encrypted"), "{open}");
    assert!(open.contains("signed in"), "{open}");
    let closed = text(&mut site(Some(row(false))), 120, 30);
    assert!(!closed.contains("encrypted"), "{closed}");
}

/// Each login says what it is for, and offers only its own ways to sign in.
#[cfg(feature = "ely")]
#[test]
fn the_two_logins_are_told_apart() {
    let game = text(&mut accounts(), 120, 30);
    assert!(game.contains("Game accounts") && game.contains("Skin site login"));
    let out = text(&mut site(None), 120, 30);
    assert!(out.contains("Not signed in to the skin site"), "{out}");
    assert!(out.contains("The game does not use it"), "{out}");
    assert!(!out.contains("Microsoft"), "{out}");
    let row = SiteRow {
        nickname: "Alex".into(),
        id: Some(7),
        skin: Some(SkinRow {
            id: 4242,
            tags: vec!["fox".into()],
            ..SkinRow::default()
        }),
        ..SiteRow::default()
    };
    let signed = text(&mut site(Some(row)), 120, 30);
    assert!(
        signed.contains("Alex") && signed.contains("signed in"),
        "{signed}"
    );
    assert!(signed.contains("skin #4242, fox"), "{signed}");
}

#[cfg(feature = "ely")]
#[test]
fn the_worn_skin_has_a_key() {
    let mut app = site(None);
    app.on_key(KeyCode::Right.into());
    let effects = app.on_key(KeyCode::Char('w').into());
    let [Effect::LoadSkins(n, SkinSource::Worn, 1, _)] = effects[..] else {
        panic!("{effects:?}");
    };
    app.on_reply(Reply::Skins(n, Ok((Vec::new(), 1))));
    let out = text(&mut app, 120, 30);
    assert!(
        out.contains("You wear no skin") && out.contains("what I wear now"),
        "{out}"
    );
}

#[cfg(feature = "ely")]
#[test]
fn skins_are_searched_into_the_list() {
    let mut app = site(None);
    app.on_key(KeyCode::Right.into());
    app.on_key(KeyCode::Char('f').into());
    for c in "fox".chars() {
        app.on_key(KeyCode::Char(c).into());
    }
    let effects = app.on_key(KeyCode::Enter.into());
    let [Effect::LoadSkins(n, SkinSource::Catalogue, 1, words)] = &effects[..] else {
        panic!("{effects:?}");
    };
    let filter = crate::cli::commands::ely::filter_of(words).unwrap();
    assert_eq!(filter.tags, ["fox"]);
    let row = SkinRow {
        id: 4242,
        tags: vec!["fox".into()],
        ..SkinRow::default()
    };
    app.on_reply(Reply::Skins(*n, Ok((vec![row], 3))));
    let out = text(&mut app, 120, 30);
    assert!(
        out.contains("#4242") && out.contains("page 1/3 · --tag"),
        "{out}"
    );

    // The next page is one of the same search, until it is ended
    let effects = app.on_key(KeyCode::Char('n').into());
    assert!(matches!(&effects[..], [Effect::LoadSkins(_, _, 2, next)] if next == words));
    let effects = app.on_key(KeyCode::Esc.into());
    assert!(matches!(&effects[..], [Effect::LoadSkins(_, _, 1, none)] if none.is_empty()));
}

fn settings() -> App {
    opened('7', |effect| {
        let Effect::LoadSettings(n) = effect else {
            return None;
        };
        let row = |key, about, overridden| SettingRow {
            key,
            about,
            configured: "~/rml/x".into(),
            effective: "~/rml/x".into(),
            default: "~/rml/x".into(),
            overridden,
            exists: true,
            writable: !overridden,
        };
        let rows = vec![
            row("versions_path", "Minecraft versions", false),
            row("instances_path", "Instances", true),
            row("servers_path", "Your own servers", false),
            row("discord", "Discord activity", false),
            row("background_effect", "Background effect", false),
        ];
        Some(Reply::Settings(*n, Ok(rows)))
    })
}

/// Every screen and overlay, with a name.
fn states() -> Vec<(&'static str, App)> {
    let mut loading = App::default();
    loading.start(Start::default());
    let mut empty = app();
    list(&mut empty, Vec::new());
    let mut all = vec![
        ("loading", loading),
        ("empty", empty),
        ("library", app()),
        ("content", with_mods()),
        ("modrinth", with_hits("mod")),
        ("curseforge", super::curseforge::with_files("mod")),
        ("curseforge plan", super::curseforge::with_plan()),
        ("versions", versions()),
        ("accounts", accounts()),
        ("settings", settings()),
        #[cfg(feature = "quilt")]
        ("quilt loaders", quilt_tab()),
        #[cfg(feature = "forge")]
        ("forge releases", forge_tab()),
        #[cfg(feature = "ely")]
        ("site", site(None)),
    ];
    #[cfg(feature = "resman-screenshots")]
    for (name, rows) in [("screenshots", 1), ("no screenshots", 0)] {
        let mut app = app();
        press(&mut app, KeyCode::Char('2'));
        let effects = press(&mut app, KeyCode::Left);
        let Effect::LoadContent(n, ..) = effects[0] else {
            panic!("{effects:?}")
        };
        let row = ContentRow {
            file: "2026-12-24_10.00.00.png".into(),
            name: "2026-12-24_10.00.00.png".into(),
            path: "/games/fun/screenshots/2026-12-24_10.00.00.png".into(),
            about: "2026-12-24 10:00 UTC".into(),
            enabled: true,
            badges: vec!["2.0 MiB".into()],
            details: vec![("Size", "2.0 MiB".into())],
            ..Default::default()
        };
        app.on_reply(Reply::Content(n, Ok(vec![row; rows])));
        all.push((name, app));
    }
    #[cfg(any(feature = "resman-resourcepacks", feature = "resman-shaders"))]
    for (name, kind) in [
        #[cfg(feature = "resman-resourcepacks")]
        ("resource packs", ContentKind::Packs),
        #[cfg(feature = "resman-shaders")]
        ("shaders", ContentKind::Shaders),
    ] {
        let mut app = app();
        press(&mut app, KeyCode::Char('2'));
        let (_, n) = turn_to(&mut app, kind);
        let row = ContentRow {
            file: "a.zip".into(),
            name: "A pack".into(),
            enabled: true,
            ..Default::default()
        };
        app.on_reply(Reply::Content(n, Ok(vec![row])));
        all.push((name, app));
    }
    #[cfg(feature = "resman-servers")]
    for (name, rows) in [("servers", 1), ("no servers", 0)] {
        let mut app = app();
        press(&mut app, KeyCode::Char('2'));
        let (kind, n) = turn_to(&mut app, ContentKind::Servers);
        assert_eq!(kind, ContentKind::Servers);
        let row = ContentRow {
            name: "Friends".into(),
            file: "play.example.org".into(),
            about: "play.example.org".into(),
            enabled: true,
            badges: vec!["hidden".into()],
            details: vec![("Address", "play.example.org".into())],
            ..Default::default()
        };
        app.on_reply(Reply::Content(n, Ok(vec![row; rows])));
        all.push((name, app));
    }
    let mut background_picker = settings();
    press(&mut background_picker, KeyCode::End);
    press(&mut background_picker, KeyCode::Enter);
    all.push(("background picker", background_picker));

    for (name, keys) in [
        ("create", "n"),
        ("confirm", "d"),
        ("copy", "c"),
        ("menu", "m"),
        ("help", "?"),
        ("launch", "o"),
        ("filter", "/fu"),
        ("query", "3sod"),
        ("logs", "6"),
        ("crash", "6c"),
        ("commands", "8"),
        ("directory", "a"),
    ] {
        let mut app = app();
        typed(&mut app, keys);
        all.push((name, app));
    }
    // The list beside the icon of a form, and the note without one
    for (name, icons) in [
        ("form icons", &["grass", "unknown"][..]),
        ("form, no icons", &[]),
    ] {
        let mut app = app();
        press(&mut app, KeyCode::Char('n'));
        let Overlay::Form(form) = &mut app.overlay else {
            panic!("no form");
        };
        form.at = form.position("icon").unwrap();
        assert!(form.ask(None, true).is_some());
        form.suggested(icons.iter().map(|n| Candidate::new(*n, "")).collect());
        all.push((name, app));
    }
    let mut filters = with_hits("mod");
    press(&mut filters, KeyCode::Char('f'));
    all.push(("filters", filters));
    let mut console = app();
    typed(&mut console, "8/version list");
    press(&mut console, KeyCode::Enter);
    press(&mut console, KeyCode::Enter);
    console.on_reply(Reply::Output(vec![
        "1.21.1  release".into(),
        "warning: one".into(),
        "漢".repeat(300).into(),
    ]));
    all.push(("console", console));
    let mut wide = app();
    let mut row = target(TargetKind::Instance, &"漢字".repeat(60), Some("neoforge"));
    row.pack = "p".repeat(500);
    list(&mut wide, vec![row]);
    wide.error("s".repeat(500));
    all.push(("wide", wide));
    let page = |lines| Page {
        title: "Title".into(),
        lines,
        scroll: 0,
    };
    let project = ProjectView {
        hit: hit("AAA", "mod"),
        facts: vec![("Type", "mod".into()), ("License", "MIT".into())],
        page: page(vec!["# Head".into(), "words ".repeat(60), "- item".into()]),
        gallery: vec![(Source::Url("x".into()), "A view".into())],
        picture: None,
    };
    let picture = ProjectView {
        picture: Some(0),
        ..project.clone()
    };
    let plan = PlanView {
        page: page(vec![
            "upgrade  sodium.jar (0.6.0) -> sodium-2.jar (0.6.13)".into(),
            "漢".repeat(300),
        ]),
        ..Default::default()
    };
    let snapshots = Overlay::Snapshots {
        instance: "fun".into(),
        list: List::default(),
    };
    for (name, overlay) in [
        ("plan", Overlay::Plan(plan)),
        ("project", Overlay::Project(Box::new(project))),
        ("picture", Overlay::Project(Box::new(picture))),
        ("snapshots", snapshots),
    ] {
        let mut app = app();
        app.overlay = overlay;
        all.push((name, app));
    }
    #[cfg(feature = "server")]
    all.extend(super::hosting::states());
    #[cfg(feature = "discord")]
    all.extend(super::discord::states());
    all
}

#[test]
fn draws_at_any_size() {
    for (_, mut app) in states() {
        for (width, height) in [
            (0, 0),
            (1, 1),
            (10, 3),
            (29, 24),
            (30, 8),
            (31, 9),
            (60, 18),
            (80, 24),
            (200, 60),
            (30, 60),
            (200, 8),
        ] {
            for colors in [Colors::True, Colors::Basic] {
                frame(&mut app, width, height, colors);
            }
        }
    }
}

#[test]
fn shows_the_state_at_80x24() {
    let shown = text(&mut app(), 80, 24);
    for wanted in [
        "Library",
        "fun",
        "fabric",
        "Details",
        "1.21.1",
        "p play",
        "~/.minecraft",
        "8 CLI",
    ] {
        assert!(shown.contains(wanted), "{wanted}\n{shown}");
    }
    let shown = text(&mut with_mods(), 80, 24);
    assert!(shown.contains("Sodium") && shown.contains("off"), "{shown}");
    assert!(text(&mut app(), 20, 5).contains("Terminal"));
    let mut help = app();
    typed(&mut help, "?");
    assert!(text(&mut help, 80, 40).contains("switch screen"));
}

#[cfg(feature = "quilt")]
#[test]
fn quilt_is_shown_with_its_loaders() {
    let shown = text(&mut quilt_tab(), 80, 24);
    assert!(
        shown.contains("Quilt") && shown.contains("0.29.2"),
        "{shown}"
    );
    let mut app = app();
    let quilt = target(TargetKind::Instance, "fun", Some("quilt"));
    list(&mut app, vec![quilt]);
    assert!(text(&mut app, 80, 24).contains("quilt"));
}

#[cfg(feature = "forge")]
#[test]
fn forge_is_shown_with_its_releases() {
    let shown = text(&mut forge_tab(), 80, 24);
    assert!(
        shown.contains("Forge") && shown.contains("52.1.0"),
        "{shown}"
    );
    let mut app = app();
    let forge = target(TargetKind::Instance, "fun", Some("forge"));
    list(&mut app, vec![forge]);
    assert!(text(&mut app, 80, 24).contains("forge"));
}

#[test]
fn the_current_tab_and_a_neighbour_fit_at_80x24() {
    let mut app = app();
    press(&mut app, KeyCode::Char('2'));
    for (at, kind) in ContentKind::ALL.iter().enumerate() {
        app.kind = *kind;
        let text = text(&mut app, 80, 24);
        let row = text.lines().find(|l| l.contains(kind.title())).unwrap();
        let before = at.checked_sub(1).map(|i| ContentKind::ALL[i]);
        let after = ContentKind::ALL.get(at + 1).copied();
        let alone = ContentKind::ALL.len() == 1;
        let mut near = before.into_iter().chain(after);
        assert!(alone || near.any(|k| row.contains(k.title())), "{row}");
    }
}

#[test]
fn no_color_uses_none() {
    for (name, mut app) in states() {
        let buffer = frame(&mut app, 80, 24, Colors::None);
        let colored = buffer
            .content()
            .iter()
            .any(|c| c.fg != Color::Reset || c.bg != Color::Reset);
        assert!(!colored, "{name}");
    }
}

#[test]
fn long_names_are_cut_and_the_state_stays() {
    let mut app = with_mods();
    let mut rows: Vec<ContentRow> = app.content.all().to_vec();
    rows[1].file = format!("{}.jar", "sodium-fabric-漢".repeat(12));
    let asked = press(&mut app, KeyCode::Char('R'));
    let Effect::LoadContent(n, ..) = asked[0] else {
        panic!()
    };
    app.on_reply(Reply::Content(n, Ok(rows)));
    for (width, height) in [(30, 8), (80, 24), (120, 30)] {
        let shown = text(&mut app, width, height);
        let row = shown.lines().find(|l| l.contains("sodium-fab")).unwrap();
        assert!(row.contains("off") && row.contains('…'), "{shown}");
    }
}

#[test]
fn text_is_measured_in_columns() {
    assert_eq!(cut_text("漢字漢字", 5), "漢字…");
    assert_eq!(cut_text("漢字", 4), "漢字");
    assert_eq!(cut_text("abc", 0), "");
    assert_eq!(wrap_text("one two three", 7), ["one two", "three"]);
    assert_eq!(wrap_text("漢字漢字", 5), ["漢字", "漢字"]);
    assert_eq!(wrap_text("", 5), [""]);
}

/// `RML_TUI_DUMP=DIR` writes the frames as SVG files to look at.
#[test]
fn dump() {
    let Ok(dir) = std::env::var("RML_TUI_DUMP") else {
        return;
    };
    for (width, height) in [(80, 24), (140, 40)] {
        for (name, mut app) in states() {
            let buffer = frame(&mut app, width, height, Colors::True);
            let hex = |c: Color, default: &str| match c {
                Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
                _ => default.to_string(),
            };
            let mut svg = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' width='{}' height='{}' \
                 font-family='monospace' font-size='13'>",
                width * 8,
                height * 17
            );
            for (i, cell) in buffer.content().iter().enumerate() {
                let (x, y) = (i % usize::from(width) * 8, i / usize::from(width) * 17);
                let mut fg = hex(cell.fg, "#d7dde4");
                let mut bg = hex(cell.bg, "#12161c");
                if cell.modifier.contains(ratatui::style::Modifier::REVERSED) {
                    std::mem::swap(&mut fg, &mut bg);
                }
                svg += &format!("<rect x='{x}' y='{y}' width='8.3' height='17.3' fill='{bg}'/>");
                let symbol = cell.symbol().replace('&', "&amp;").replace('<', "&lt;");
                if !symbol.trim().is_empty() {
                    let y = y + 13;
                    svg += &format!("<text x='{x}' y='{y}' fill='{fg}'>{symbol}</text>");
                }
            }
            svg += "</svg>";
            std::fs::write(format!("{dir}/{name}-{width}.svg"), svg).unwrap();
        }
    }
}

#[test]
fn the_library_is_divided_into_sections() {
    let mut app = app();
    for (width, height) in [(120, 30), (80, 24), (60, 12)] {
        for _ in 0..4 {
            let out = text(&mut app, width, height);
            let name = app.selected().unwrap().target.name.clone();
            // The bar at the top names the selection too
            assert!(out.lines().skip(2).any(|l| l.contains(&name)), "{out}");
            app.on_key(KeyCode::Down.into());
        }
        app.on_key(KeyCode::Home.into());
    }
    let out = text(&mut app, 120, 30);
    let at = |name: &str| out.lines().position(|l| l.contains(name)).unwrap();
    assert!(at("── My instances") < at("── Game directories"));
    assert!(at("── Game directories") < at("── Installed versions"));
    // Found rows are ordered by how well they fit
    app.library.filter("1.21");
    assert!(!text(&mut app, 120, 30).contains("── "));
}

#[test]
fn new_backgrounds_animate_in_empty_cells() {
    for (effect, glyph) in [
        (BackgroundEffect::EnderRain, "╲"),
        (BackgroundEffect::Fireflies, "✧"),
        (BackgroundEffect::Snow, "❄"),
    ] {
        let mut app = app();
        app.background_effect = BackgroundEffect::Off;
        let plain = frame(&mut app, 80, 24, Colors::True);
        let monochrome = frame(&mut app, 80, 24, Colors::None);

        app.background_effect = effect;
        let first = frame(&mut app, 80, 24, Colors::True);
        app.animation += 65;
        let later = frame(&mut app, 80, 24, Colors::True);
        assert!(first.content().iter().any(|cell| cell.symbol() == glyph));
        assert_ne!(first, later);
        for (old, drawn) in plain.content().iter().zip(later.content()) {
            if old.symbol() != " " {
                assert_eq!(old, drawn);
            }
        }
        assert_eq!(monochrome, frame(&mut app, 80, 24, Colors::None));
    }
}

#[cfg(any(
    feature = "resman-resourcepacks",
    feature = "resman-shaders",
    feature = "resman-servers"
))]
fn turn_to(app: &mut App, wanted: ContentKind) -> (ContentKind, u64) {
    loop {
        let effects = press(app, KeyCode::Right);
        if let [Effect::LoadContent(n, _, kind)] = effects[..]
            && kind == wanted
        {
            return (kind, n);
        }
    }
}

#[tokio::test]
async fn the_icons_of_a_form_are_listed_beside_the_preview() {
    let (_, mut app) = states().into_iter().find(|s| s.0 == "form icons").unwrap();
    let Overlay::Form(form) = &mut app.overlay else {
        panic!("no form");
    };
    form.set("icon", "grass");
    let (sender, _receiver) = tokio::sync::mpsc::unbounded_channel();
    let mut picker = ratatui_image::picker::Picker::halfblocks();
    picker.set_protocol_type(ratatui_image::picker::ProtocolType::Halfblocks);
    let images = Images::new(Some(picker), true, sender);
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal
        .draw(|frame| draw(frame, &app, Theme::new(Colors::True), &images))
        .unwrap();
    let shown: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(
        shown.contains("grass") && shown.contains("unknown"),
        "{shown}"
    );
}
