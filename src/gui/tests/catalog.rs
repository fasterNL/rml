//! The pages of Modrinth, a project and the versions: what deletes and replaces,
//! and their pictures.

use iced::Size;
use serde_json::{from_value, json};

use super::Bench;
use crate::gui::app::Message;
use crate::gui::pages;
use crate::gui::pages::testing::{
    ProjectMessage, ProjectTab, Target, VersionsMessage, VersionsTab,
};
use crate::gui::route::{Destination, Route, Section};
use crate::shared::curseforge::Site;

const WIDE: Size = Size::new(1280.0, 800.0);

/// An installed version, as far as the pages look.
fn installed(bench: &Bench, id: &str) -> std::path::PathBuf {
    let dir = bench.dir.path().join("versions").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{id}.json"));
    std::fs::write(
        file,
        r#"{"javaVersion":{"majorVersion":21,"component":"x"}}"#,
    )
    .unwrap();
    dir
}

fn targets(bench: &Bench) -> Vec<Target> {
    let target = |name: &str, game: &str, loader: &str| Target {
        to: Destination::Instance(name.into()),
        name: name.into(),
        dir: bench.dir.path().join(name),
        game: Some(game.into()),
        loaders: vec![loader.into()],
    };
    vec![target("Fabric Survival", "1.21.1", "fabric")]
}

async fn versions(bench: &mut Bench, message: VersionsMessage) {
    bench
        .run(Message::Page(pages::Message::Versions(message)))
        .await;
}

async fn project(bench: &mut Bench, message: ProjectMessage) {
    bench
        .run(Message::Page(pages::Message::Project(message)))
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_version_is_removed_only_after_a_yes() {
    let mut bench = Bench::new("{}");
    let (gone, kept) = (installed(&bench, "1.21.1"), installed(&bench, "1.20.1"));
    bench
        .run(Message::Go(Route::Section(Section::Versions)))
        .await;
    versions(&mut bench, VersionsMessage::AskRemove("1.21.1".into())).await;
    assert!(gone.is_dir());
    bench.run(Message::No).await;
    assert!(gone.is_dir());
    versions(&mut bench, VersionsMessage::AskRemove("1.21.1".into())).await;
    bench.run(Message::Yes).await;
    assert!(!gone.exists() && kept.is_dir());
}

#[test]
fn an_existing_file_is_replaced_only_if_allowed() {
    let mut page = crate::gui::pages::testing::ProjectPage::default();
    assert!(page.planned(false, false));
    assert!(!page.planned(true, false));
    assert!(page.planned(true, true));
}

async fn shoot(bench: &mut Bench, name: &str) {
    super::save(&bench.picture(WIDE).await, &format!("dark/{name}"));
}

#[tokio::test(flavor = "multi_thread")]
async fn catalog_pictures() {
    let mut bench = Bench::new(r#"{ "mode": "dark" }"#);
    let go = |section| Message::Go(Route::Section(section));
    bench.run(go(Section::Modrinth)).await;
    let hit = |n: usize, title: &str, author: &str, about: &str| {
        from_value(json!({
            "project_id": n.to_string(), "project_type": "mod", "slug": title,
            "author": author, "title": title, "description": about, "categories": [],
            "display_categories": ["fabric", "optimization"], "versions": [],
            "downloads": 48_000_000 / n, "follows": 12, "date_created": "2024-01-01",
            "date_modified": "2026-11-20"
        }))
        .unwrap()
    };
    let hits = vec![
        hit(
            1,
            "Sodium",
            "jellysquid3",
            "The fastest rendering optimization mod.",
        ),
        hit(
            2,
            "Iris Shaders",
            "coderbot",
            "A modern shader pack loader for Minecraft.",
        ),
        hit(
            3,
            "Lithium",
            "jellysquid3",
            "No-compromises game logic optimization.",
        ),
        hit(
            4,
            "Mod Menu",
            "Prospector",
            "Adds a mod menu to view the list of mods.",
        ),
        hit(
            5,
            "Fabric API",
            "modmuss50",
            "Core library for most Fabric mods.",
        ),
    ];
    let all = targets(&bench);
    let env = &bench.app.env;
    bench.app.pages.modrinth().show(all, hits, env);
    shoot(&mut bench, "modrinth").await;

    let route = Route::Project {
        site: Site::Modrinth,
        id: "sodium".into(),
        into: None,
        install: false,
        version: None,
    };
    bench.run(Message::Go(route)).await;
    let found = from_value(json!({
        "id": "AANobbMI", "slug": "sodium", "title": "Sodium", "project_type": "mod",
        "description": "The fastest and most compatible rendering optimization mod.",
        "body": "## Features\n\nSodium makes the game **much** faster. See [the wiki](https://example.org).\n\n- A new chunk renderer\n- Fewer draw calls\n- Fixes for graphical bugs\n\n```\n-Dsodium.debug=true\n```",
        "client_side": "required", "server_side": "unsupported", "downloads": 48_000_000u64,
        "followers": 21_000, "loaders": ["fabric", "neoforge", "quilt"],
        "game_versions": ["1.16.3", "1.21.1"], "source_url": "https://example.org",
        "updated": "2026-11-20T10:00:00Z"
    }))
    .unwrap();
    let version = |id: &str, number: &str, game: &str, channel: &str| {
        from_value(json!({
            "id": id, "version_number": number, "name": number, "version_type": channel,
            "game_versions": [game], "loaders": ["fabric"],
            "date_published": "2026-10-01T00:00:00Z",
            "files": [{"filename": "sodium.jar", "primary": true}]
        }))
        .unwrap()
    };
    let list = vec![
        version("a", "0.6.13", "1.21.1", "release"),
        version("b", "0.6.14-beta", "1.21.4", "beta"),
    ];
    let all = targets(&bench);
    let env = &bench.app.env;
    bench.app.pages.project().show(found, list, all, env);
    shoot(&mut bench, "project").await;
    project(&mut bench, ProjectMessage::Tab(ProjectTab::Versions)).await;
    shoot(&mut bench, "project-versions").await;

    for id in ["1.21.1", "1.20.1"] {
        installed(&bench, id);
    }
    bench.run(go(Section::Versions)).await;
    let env = &bench.app.env;
    bench.app.pages.versions().show(
        vec![
            ("26.2", "release", "2026-09-12"),
            ("1.21.4", "release", "2024-12-03"),
            ("1.21.1", "release", "2024-08-08"),
            ("1.20.1", "release", "2023-06-12"),
            ("1.19.4", "release", "2023-03-14"),
        ],
        env,
    );
    versions(&mut bench, VersionsMessage::Choose("1.21.1".into())).await;
    shoot(&mut bench, "versions").await;
    versions(&mut bench, VersionsMessage::Tab(VersionsTab::Java)).await;
    shoot(&mut bench, "versions-java").await;
}
