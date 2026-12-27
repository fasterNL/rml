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

    pub(super) async fn shoot(&mut self, name: &str, size: Size) -> image::RgbaImage {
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

        // The dialog that stands in for the picker
        bench.page(LibraryMessage::Folder(String::new())).await;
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

/// Home, the forms and their states.
#[tokio::test(flavor = "multi_thread")]
async fn home_and_the_forms() {
    use super::forms::{prism, releases};
    use crate::gui::pages::testing::{
        Field, HomeMessage, ImportMessage, LaunchMessage, LaunchStart, NewMessage, OwnServer,
        Project, ServerWord, Update,
    };
    for mode in [Mode::Dark, Mode::Light] {
        let name = |what: &str| format!("{}/{what}", mode.id());
        let mut bench = Bench::new(&prefs(mode));
        bench.go(Route::Section(Section::Home)).await;
        assert!(drawn(&bench.shoot(&name("home-empty"), WIDE).await));
        // Instances on the disk, with a world, a server and screenshots
        let played = [
            ("Fabric Survival", "1.21.1", "fabric", "chest", 30),
            ("Vanilla 26.2", "26.2", "", "grass", 48),
            ("NeoForge Testing", "1.21.1", "neoforge", "sword", 72),
            ("Quilt Lab", "1.21.1", "quilt", "server", 120),
        ];
        let now = std::time::SystemTime::now();
        let now = now.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        for (instance, version, loader, icon, hours) in played {
            let dir = bench.dir.path().join("instances").join(instance);
            std::fs::create_dir_all(dir.join("saves/Winter")).unwrap();
            std::fs::write(dir.join("saves/Winter/level.dat"), b"x").unwrap();
            let loader = if loader.is_empty() {
                String::new()
            } else {
                format!(r#", "{loader}": "latest""#)
            };
            let config =
                format!(r#"{{ "version_id": "{version}", "username": "Kestrel_Ash"{loader} }}"#);
            std::fs::write(dir.join("rml.json"), config).unwrap();
            let last = now - hours * 3600;
            let time = format!(r#"{{ "total_seconds": 284400, "last_played": {last} }}"#);
            std::fs::write(dir.join("rml-playtime.json"), time).unwrap();
            let bytes = crate::icons::DEFAULTS
                .iter()
                .find(|i| i.0 == format!("{icon}.png"));
            std::fs::write(dir.join("icon.png"), bytes.unwrap().1).unwrap();
        }
        let shots = bench
            .dir
            .path()
            .join("instances/Fabric Survival/screenshots");
        // Without a screenshot the card has the icon of the world
        let world = shots.with_file_name("saves").join("Winter/icon.png");
        std::fs::write(world, crate::icons::DEFAULTS[0].1).unwrap();
        bench.go(Route::Section(Section::Library)).await;
        bench.go(Route::Section(Section::Home)).await;
        assert!(drawn(&bench.shoot(&name("home-world"), WIDE).await));
        std::fs::create_dir_all(&shots).unwrap();
        for n in 1..=4 {
            std::fs::write(
                shots.join(format!("2026-12-0{n}_18.00.00.png")),
                crate::icons::DEFAULTS[n].1,
            )
            .unwrap();
        }
        let view = image::RgbImage::from_fn(1280, 720, |x, y| {
            let ground = y > 420 + (x / 80 % 5) * 24;
            image::Rgb(if ground {
                [60, 120 + (x / 16 % 3) as u8 * 12, 50]
            } else {
                [110, 170, 200 + (y / 16) as u8]
            })
        });
        view.save(shots.join("2026-12-05_18.00.00.png")).unwrap();
        bench.go(Route::Section(Section::Library)).await;
        bench.go(Route::Section(Section::Home)).await;
        bench.shoot(&name("home-offline"), WIDE).await;
        let server = |title: &str, about: &str, state| OwnServer {
            name: title.into(),
            about: about.into(),
            state,
            icon: None,
        };
        let home = pages::Message::Home;
        let servers = vec![
            server(
                "Vanilla home",
                "vanilla 1.21.1 · 3 online",
                ServerWord::Running,
            ),
            server("Build world", "paper 1.21.1", ServerWord::Stopped),
        ];
        bench.send(home(HomeMessage::Servers(1, Ok(servers)))).await;
        let update = Update {
            name: "Fabric Survival".into(),
            about: "1 mod: sodium.jar 0.6.12 → 0.6.13".into(),
        };
        // Each block was asked twice by now: on both visits
        for asked in 1..=2 {
            let found = Ok(vec![update.clone()]);
            bench.send(home(HomeMessage::Updates(asked, found))).await;
            let project = Project {
                id: "fabulously-optimized".into(),
                title: "Cozy Journey".into(),
                about: "A calm pack for long evenings with friends.".into(),
                icon: None,
            };
            let found = Ok(vec![project]);
            bench.send(home(HomeMessage::Discover(asked, found))).await;
        }
        assert!(drawn(&bench.shoot(&name("home"), WIDE).await));
        bench
            .shoot(&name("home-tall"), Size::new(1280.0, 1300.0))
            .await;
        bench.shoot(&name("home"), SMALL).await;

        bench.go(Route::InstanceNew).await;
        bench.shoot(&name("new-error"), WIDE).await;
        let new = pages::Message::InstanceNew;
        let loaded = Ok(releases().into());
        bench.send(new(NewMessage::Loaded(1, loaded))).await;
        assert!(drawn(&bench.shoot(&name("new"), WIDE).await));
        bench.shoot(&name("new"), SMALL).await;
        bench.send(new(NewMessage::Next)).await;
        bench.send(new(NewMessage::Name("a/b".into()))).await;
        bench.shoot(&name("new-name"), WIDE).await;
        bench.send(new(NewMessage::Name("Mine".into()))).await;
        bench.send(new(NewMessage::Next)).await;
        bench.send(new(NewMessage::Advanced)).await;
        bench.shoot(&name("new-options"), WIDE).await;
        bench.shoot(&name("new-options"), SMALL).await;

        bench.go(Route::InstanceImport).await;
        bench.shoot(&name("import-empty"), WIDE).await;
        let source = prism(bench.dir.path());
        let import = pages::Message::InstanceImport;
        let path = source.display().to_string();
        bench.send(import(ImportMessage::Path(path))).await;
        bench.send(import(ImportMessage::Read)).await;
        assert!(drawn(&bench.shoot(&name("import"), WIDE).await));
        bench
            .shoot(&name("import-tall"), Size::new(1280.0, 1200.0))
            .await;
        bench.shoot(&name("import"), SMALL).await;
        bench
            .send(import(ImportMessage::Path("/nothing".into())))
            .await;
        bench.send(import(ImportMessage::Read)).await;
        bench.shoot(&name("import-error"), WIDE).await;

        bench.go(Route::Launch("Fabric Survival".into())).await;
        assert!(drawn(&bench.shoot(&name("launch"), WIDE).await));
        bench.shoot(&name("launch"), SMALL).await;
        let launch = pages::Message::Launch;
        bench
            .send(launch(LaunchMessage::Start(LaunchStart::Server)))
            .await;
        let width = LaunchMessage::Text(Field::Width, "800".into());
        bench.send(launch(width)).await;
        bench.send(launch(LaunchMessage::Play)).await;
        bench.send(launch(LaunchMessage::Advanced)).await;
        bench
            .shoot(&name("launch-advanced"), Size::new(1280.0, 1800.0))
            .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_instance() {
    use super::instance::{instance, jar};
    use crate::gui::pages::testing::{
        ActionMessage, ContentMessage, InstanceMessage, SettingKey, SettingsMessage, WorldMessage,
    };
    use crate::shared::content::ContentKind;

    let tabs = [
        (InstanceTab::Overview, "overview"),
        (InstanceTab::Mods, "mods"),
        (InstanceTab::ResourcePacks, "resourcepacks"),
        (InstanceTab::Shaders, "shaders"),
        (InstanceTab::Worlds, "worlds"),
        (InstanceTab::Servers, "servers"),
        (InstanceTab::Screenshots, "screenshots"),
        (InstanceTab::Snapshots, "snapshots"),
        (InstanceTab::Logs, "logs"),
        (InstanceTab::Settings, "settings"),
    ];
    for mode in [Mode::Dark, Mode::Light] {
        let name = |what: &str| format!("{}/instance-{what}", mode.id());
        let mut bench = Bench::new(&prefs(mode));
        let dir = instance(&bench, "Fabric Survival");
        jar(
            &dir.join("mods/fabric-api.jar"),
            "fabric-api",
            "Fabric API",
            "0.115.0+1.21.1",
        );
        let instances = rmlib::extra::instances::Instances::at(dir.parent().unwrap());
        let snapshots = instances.snapshots("Fabric Survival").unwrap();
        snapshots
            .create(Some("before adding mods"), |_| {})
            .unwrap();
        bench.open("Fabric Survival", InstanceTab::Overview).await;

        bench.app.pages.instance().forget();
        assert!(drawn(&bench.shoot(&name("loading"), WIDE).await));
        let env = &bench.app.env;
        let _ = bench
            .app
            .pages
            .instance()
            .fail("rml.json: line 3 is not valid", env);
        assert!(drawn(&bench.shoot(&name("error"), WIDE).await));

        for (tab, what) in tabs {
            bench.open("Fabric Survival", tab).await;
            assert!(drawn(&bench.shoot(&name(what), WIDE).await));
            bench.shoot(&name(what), SMALL).await;
        }

        let set = SettingsMessage::Set(SettingKey::Ram, "8G".into());
        bench.on(InstanceMessage::Settings(set)).await;
        bench.shoot(&name("settings-changed"), SMALL).await;

        bench.open("Fabric Survival", InstanceTab::Mods).await;
        let pick = ContentMessage::PickAll(ContentKind::Mods, true);
        bench.on(InstanceMessage::Content(pick)).await;
        bench.shoot(&name("mods-picked"), SMALL).await;
        let export = InstanceMessage::Actions(ActionMessage::AskExport);
        bench.on(export).await;
        bench.shoot(&name("export"), SMALL).await;
        let backup = InstanceMessage::Worlds(WorldMessage::AskBackup(None));
        bench.on(backup).await;
        bench.shoot(&name("backup"), WIDE).await;
        bench.on(InstanceMessage::Close).await;
        let menu = InstanceMessage::Menu(crate::gui::pages::testing::HeaderMenu::More);
        bench.on(menu).await;
        bench.shoot(&name("menu"), WIDE).await;

        let empty = instance_empty(&bench);
        for (tab, what) in tabs {
            bench.open(&empty, tab).await;
            assert!(drawn(
                &bench.shoot(&name(&format!("{what}-empty")), SMALL).await
            ));
        }
    }
}

/// An instance with nothing in it.
fn instance_empty(bench: &Bench) -> String {
    let dir = bench.dir.path().join("instances/Empty");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("rml.json"), r#"{ "version_id": "26.2" }"#).unwrap();
    "Empty".into()
}

#[tokio::test]
async fn appearance_commands_and_settings_are_drawn() {
    use crate::gui::pages::{Message as Page, testing};
    let mut bench = Bench::new(&prefs(Mode::Dark));
    let go = |section| Message::Go(Route::Section(section));
    bench.run(go(Section::Appearance)).await;
    let edit = testing::AppearanceMessage::Edit("RML".into(), true);
    bench.run(Message::Page(Page::Appearance(edit))).await;
    assert!(drawn(&bench.shoot("theme-editor", WIDE).await));
    bench.run(go(Section::Commands)).await;
    let choose = testing::CommandsMessage::Choose("instance delete".into());
    bench.run(Message::Page(Page::Commands(choose))).await;
    assert!(drawn(&bench.shoot("commands", WIDE).await));
    bench.run(go(Section::Settings)).await;
    assert!(drawn(&bench.shoot("settings", WIDE).await));
}

/// The font of the system, whichever it is here.
#[tokio::test(flavor = "multi_thread")]
async fn the_system_font() {
    let mut bench = Bench::new(r#"{ "font": "system" }"#);
    bench.go(Route::Section(Section::Appearance)).await;
    assert!(drawn(&bench.shoot("system-font", WIDE).await));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_palette_finds_and_steps() {
    let mut bench = Bench::new("{}");
    bench.go(Route::Section(Section::Library)).await;
    bench.run(Message::Palette).await;
    assert!(drawn(&bench.shoot("palette", WIDE).await));
    let down = || {
        let key = iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown);
        Message::Key(key, iced::keyboard::Modifiers::empty())
    };
    bench.run(down()).await;
    bench
        .run(Message::PaletteTyped(
            crate::gui::strings::palette::themes().into(),
        ))
        .await;
    assert!(drawn(&bench.shoot("palette-found", SMALL).await));
    bench.run(Message::PaletteTyped("xyz".into())).await;
    bench.shoot("palette-nothing", WIDE).await;
    bench
        .run(Message::PaletteTyped(
            crate::gui::strings::nav_servers().into(),
        ))
        .await;
    bench.run(Message::PaletteChosen).await;
    assert!(bench.app.palette.is_none());
    assert_eq!(bench.app.route, Route::Section(Section::Servers));
}
