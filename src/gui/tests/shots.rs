//! Pages as pictures. With `RML_GUI_SHOTS=DIR` they are written there, to be
//! compared with the mockups: `make gui-shots`.

use iced::Size;

use super::Bench;
use crate::gui::app::Message;
use crate::gui::games::Spec;
use crate::gui::pages::testing::LibraryMessage;
use crate::gui::pages::{self};
use crate::gui::prefs::{Change, Density, LibraryView, Mode, NavPosition};
use crate::gui::route::{InstanceTab, Route, Section};
use crate::gui::tasks::{Changed, Job};
use crate::gui::widgets::popup::Place;
use crate::shared::images::Source;
use crate::shared::library::{LibraryRow, Target, TargetKind};

const WIDE: Size = Size::new(1280.0, 800.0);
const SMALL: Size = Size::new(960.0, 640.0);
/// In seconds since 1970.
const NOW: u64 = 1_797_780_000;
const DAY: u64 = 24 * 3600;

/// The library of the mockups.
fn rows(dir: &std::path::Path) -> Vec<LibraryRow> {
    let instance = |name: &str, version: &str, loader, icon: &str, ago: u64, seconds| {
        let file = dir.join(format!("{icon}.png"));
        let bytes = crate::icons::DEFAULTS
            .iter()
            .find(|i| i.0 == format!("{icon}.png"));
        std::fs::write(&file, bytes.unwrap().1).unwrap();
        LibraryRow {
            target: Target {
                name: name.into(),
                dir: dir.join(name),
                version: Some(version.into()),
                loader,
                saved: true,
                ..Target::default()
            },
            seconds,
            last_played: Some(NOW - ago),
            icon: Some(Source::File(file)),
            details: vec![
                ("Minecraft", version.into()),
                ("Mods", "12".into()),
                ("Memory", "6G".into()),
            ],
            ..LibraryRow::default()
        }
    };
    let (fabric, quilt) = (Some("fabric"), Some("quilt"));
    let hour = 3600;
    let mut rows = vec![
        instance(
            "Fabric Survival",
            "1.21.1",
            fabric,
            "chest",
            30 * hour,
            79 * hour,
        ),
        instance("Vanilla 26.2", "26.2", None, "grass", 2 * DAY, 17 * hour),
        instance(
            "NeoForge Testing",
            "1.21.1",
            Some("neoforge"),
            "sword",
            3 * DAY,
            27 * hour,
        ),
        instance(
            "Quilt pack for the big winter build with friends and their neighbours",
            "1.20.1",
            quilt,
            "unknown",
            4 * DAY,
            47 * hour,
        ),
        instance("Quilt Lab", "1.21.1", quilt, "server", 5 * DAY, 8 * hour),
        instance(
            "Cozy Journey 3.2.0",
            "1.21.1",
            fabric,
            "chest",
            8 * DAY,
            8 * hour,
        ),
        instance("Зимняя сборка", "1.20.4", None, "sword", 15 * DAY, hour),
        instance("Beta 1.7.3 museum", "b1.7.3", None, "server", 90 * DAY, 900),
    ];
    rows[5].pack = "Cozy Journey".into();
    rows.push(LibraryRow {
        broken: true,
        target: Target {
            name: "Old test".into(),
            dir: dir.join("Old test"),
            ..Target::default()
        },
        details: vec![("Problem", "rml.json: line 3 is not valid".into())],
        ..LibraryRow::default()
    });
    let folder = |path: &str, name: &str| LibraryRow {
        target: Target {
            kind: TargetKind::Directory,
            name: name.into(),
            dir: path.into(),
            ..Target::default()
        },
        ..LibraryRow::default()
    };
    let usual = crate::shared::library::usual();
    rows.push(folder(&usual.display().to_string(), "~/.minecraft"));
    rows.push(folder(
        "/home/player/games/old-launcher",
        "~/games/old-launcher",
    ));
    for id in ["26.2", "1.21.1"] {
        rows.push(LibraryRow {
            target: Target {
                kind: TargetKind::Version,
                name: id.into(),
                version: Some(id.into()),
                ..Target::default()
            },
            details: vec![("Loaders", "Fabric 0.16.9".into())],
            ..LibraryRow::default()
        });
    }
    rows
}

impl Bench {
    /// Shows the library of the mockups, pictures and all.
    async fn fill(&mut self) {
        let rows = rows(self.dir.path());
        let env = &self.app.env;
        let effect = self.app.pages.library().show(NOW, Ok(rows), env);
        for one in effect.0 {
            if let crate::gui::effect::Do::Image(source) = one {
                let task = self.app.env.images.load(source).map(Message::Image);
                self.settle(task).await;
            }
        }
    }

    async fn shoot(&mut self, name: &str, size: Size) -> image::RgbaImage {
        let picture = self.picture(size).await;
        super::save(&picture, name);
        picture
    }

    async fn set(&mut self, change: Change) {
        // What a page asks for: only its own pages may, so the library does
        let Change::LibraryView(view) = change else {
            unreachable!("other preferences are in the file");
        };
        self.page(LibraryMessage::View(view)).await;
    }
}

fn prefs(mode: Mode) -> String {
    format!(r#"{{ "mode": "{}" }}"#, mode.id())
}

/// Some text or picture is there, not only a ground.
fn drawn(picture: &image::RgbaImage) -> bool {
    let mut colors: Vec<_> = picture.pixels().step_by(7).collect();
    colors.sort_by_key(|p| p.0);
    colors.dedup();
    colors.len() > 50
}

#[tokio::test(flavor = "multi_thread")]
async fn library() {
    for mode in [Mode::Dark, Mode::Light] {
        let name = |state: &str| format!("{}/library{state}", mode.id());
        let mut bench = Bench::new(&prefs(mode));
        assert!(drawn(&bench.shoot(&name("-loading"), WIDE).await));
        let nothing = Ok(Vec::new());
        let env = &bench.app.env;
        let _ = bench.app.pages.library().show(NOW, nothing, env);
        assert!(drawn(&bench.shoot(&name("-empty"), WIDE).await));
        let error = Err("/home/player/rml/instances: permission denied".into());
        let env = &bench.app.env;
        let _ = bench.app.pages.library().show(NOW, error, env);
        assert!(drawn(&bench.shoot(&name("-error"), WIDE).await));
        bench.fill().await;
        let grid = bench.shoot(&name(""), WIDE).await;
        assert!(drawn(&grid));
        bench.shoot(&name(""), SMALL).await;
        bench.set(Change::LibraryView(LibraryView::List)).await;
        let list = bench.shoot(&name("-list"), WIDE).await;
        assert!(grid != list);
        bench.shoot(&name("-list"), SMALL).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_lies_over_the_library() {
    for mode in [Mode::Dark, Mode::Light] {
        let name = |what: &str| format!("{}/{what}", mode.id());
        let mut bench = Bench::new(&prefs(mode));
        bench.fill().await;
        let plain = bench.shoot(&name("library"), WIDE).await;
        let row = bench.app.pages.library().row("Vanilla 26.2");

        bench
            .page(LibraryMessage::Menu(row.clone(), Place::End))
            .await;
        assert!(plain != bench.shoot(&name("menu"), WIDE).await);
        bench.page(LibraryMessage::CloseMenu).await;

        bench.page(LibraryMessage::Details(row.clone())).await;
        assert!(plain != bench.shoot(&name("details"), WIDE).await);
        bench.page(LibraryMessage::CloseDetails).await;

        bench.page(LibraryMessage::AskFolder).await;
        bench.page(LibraryMessage::AddFolder).await;
        assert!(plain != bench.shoot(&name("folder"), WIDE).await);
        bench.page(LibraryMessage::CloseFolder).await;

        bench.page(LibraryMessage::AskDelete(row)).await;
        assert!(plain != bench.shoot(&name("delete"), WIDE).await);
        bench.run(Message::No).await;
        assert!(plain == bench.shoot(&name("library"), WIDE).await);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_and_the_tray() {
    let log = [
        "[19:22:01] [main/INFO]: Loading Minecraft 1.21.1 with Fabric Loader 0.16.9",
        "[19:22:03] [main/WARN]: Mod sodium-extra uses the version 0.6.0, which is not compatible",
        "[19:22:04] [Render thread/INFO]: Мир «Зима» загружен",
        "[19:22:05] [Render thread/ERROR]: Failed to load a sound",
        "    at net.minecraft.client.sound.SoundLoader.load(SoundLoader.java:42)",
    ];
    for mode in [Mode::Dark, Mode::Light] {
        let mut bench = Bench::new(&prefs(mode));
        bench.fill().await;
        let games = &mut bench.app.env.games;
        let mut script = String::from("true");
        for line in log {
            script.push_str(&format!("; echo '{line}'"));
        }
        script.push_str("; exit 1");
        games.program = Some(("sh", vec!["-c".into(), script]));
        let spec = Spec::instance("Fabric Survival", "1.21.1 · Fabric".into(), true);
        let key = spec.key.clone();
        games.add(spec, None);
        let task = games.start(&key, std::time::Instant::now());
        #[cfg(unix)]
        bench.settle(task.map(Message::Game)).await;
        #[cfg(not(unix))]
        drop(task);

        let failing = Job::files("Install Sodium 0.6.5", Changed::Library, || {
            Err("api.modrinth.com did not answer in time".into())
        });
        bench.app.env.tasks.add(failing);
        let task = bench.app.env.tasks.next().map(Message::Task);
        bench.settle(task).await;
        let slow = Job::online(
            "Prepare Quilt Lab",
            Changed::Library,
            |progress| async move {
                progress.stage("Libraries");
                std::future::pending().await
            },
        );
        bench.app.env.tasks.add(slow);
        let _running = bench.app.env.tasks.next();
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        let _ = bench.app.update(Message::Go(Route::Game(key)));
        let name = |what: &str| format!("{}/{what}", mode.id());
        assert!(drawn(&bench.shoot(&name("game"), WIDE).await));
        bench.shoot(&name("game"), SMALL).await;
        let _ = bench.app.update(Message::Tray(true));
        assert!(drawn(&bench.shoot(&name("tray"), WIDE).await));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_way_to_set_it_up_is_drawn() {
    for position in NavPosition::ALL {
        for density in Density::ALL {
            let (nav, density) = (position.id(), density.id());
            let text = format!(
                r#"{{ "navPosition": "{nav}", "density": "{density}", "radius": 0,
                    "font": "manrope", "mode": "light" }}"#
            );
            let mut bench = Bench::new(&text);
            bench.fill().await;
            let name = format!("layouts/{nav}-{density}");
            assert!(drawn(&bench.shoot(&name, WIDE).await));
            // Much smaller than allowed, and nothing may panic
            bench.picture(Size::new(240.0, 120.0)).await;
        }
    }
}

/// Every route shows something, also the pages that are still to come.
#[tokio::test(flavor = "multi_thread")]
async fn every_page_is_drawn() {
    let mut bench = Bench::new("{}");
    let name = "Зима".to_string();
    let tab = InstanceTab::Overview;
    let mut routes: Vec<Route> = Section::ALL.iter().copied().map(Route::Section).collect();
    routes.extend([
        Route::Instance { name, tab },
        Route::InstanceNew,
        Route::InstanceImport,
        Route::Launch("26.2".into()),
        Route::Game("nothing".into()),
    ]);
    for (n, route) in routes.into_iter().enumerate() {
        let _ = bench.app.update(Message::Go(route));
        assert!(drawn(&bench.shoot(&format!("pages/{n:02}"), SMALL).await));
    }
    let _: Option<pages::Message> = None;
}

/// A letter the fonts do not have is drawn as the same box as any other.
#[test]
fn cyrillic_letters_are_in_every_font() {
    use iced::advanced::graphics::text::cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping};
    super::load_fonts();
    let mut system = iced::advanced::graphics::text::font_system()
        .write()
        .unwrap();
    let system = system.raw();
    for family in ["Adwaita Sans", "Manrope", "JetBrains Mono"] {
        let mut buffer = Buffer::new(system, Metrics::new(14.0, 20.0));
        let attrs = Attrs::new().family(Family::Name(family));
        let text = "Съешь ещё этих мягких французских булок, ЇҐЄІ – «да»…";
        buffer.set_text(system, text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(system, false);
        for glyph in buffer.layout_runs().flat_map(|run| run.glyphs.iter()) {
            assert_ne!(glyph.glyph_id, 0, "{family}: {glyph:?}");
            let face = system.db().face(glyph.font_id).unwrap();
            assert_eq!(face.families[0].0, family);
        }
    }
}
