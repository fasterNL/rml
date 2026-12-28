//! What leads to Modrinth chooses the target and the type, and the page of a
//! project says what the target has and how far an install is.

use rmlib::extra::modrinth::ProjectType;
use serde_json::{from_value, json};

use super::Bench;
use crate::gui::app::Message;
use crate::gui::pages;
use crate::gui::pages::testing::{ProjectMessage, Target};
use crate::gui::route::{Destination, Route};
use crate::gui::tasks::{Changed, Job, State};
use crate::shared::curseforge::Site;
use crate::shared::modrinth::Installed;

fn targets(bench: &Bench) -> Vec<Target> {
    let target = |to: Destination, name: &str, game: &str, loader: &str| Target {
        to,
        name: name.into(),
        dir: bench.dir.path().join(name),
        game: Some(game.into()),
        loaders: vec![loader.into()],
    };
    vec![
        target(
            Destination::Instance("Last".into()),
            "Last",
            "1.21.1",
            "fabric",
        ),
        target(
            Destination::Instance("Other".into()),
            "Other",
            "1.20.1",
            "forge",
        ),
        target(
            Destination::Server("Friends".into()),
            "Friends",
            "1.20.4",
            "paper",
        ),
    ]
}

#[tokio::test(flavor = "multi_thread")]
async fn the_search_opens_for_what_one_came_from() {
    let mut bench = Bench::new("{}");
    let all = targets(&bench);
    let cases = [
        (
            Destination::Instance("Other".into()),
            ProjectType::Mod,
            "1.20.1",
            Some("forge"),
        ),
        (
            Destination::Instance("Other".into()),
            ProjectType::Shader,
            "1.20.1",
            None,
        ),
        (
            Destination::Server("Friends".into()),
            ProjectType::Plugin,
            "1.20.4",
            Some("paper"),
        ),
        (
            Destination::Instance("Last".into()),
            ProjectType::Resourcepack,
            "1.21.1",
            None,
        ),
    ];
    // The same page, one visit after another: nothing stays of the one before
    for (into, kind, game, loader) in cases {
        let route = Route::Find {
            site: Site::Modrinth,
            into: Some(into.clone()),
            kind,
        };
        let env = &bench.app.env;
        bench.app.pages.modrinth().arrive(&route, all.clone(), env);
        let (chosen, target, games, loaders) = bench.app.pages.modrinth().chosen();
        assert_eq!((chosen, target), (Some(kind), Some(into)));
        assert_eq!(games, [game]);
        match loader {
            Some(loader) => assert!(loaders.iter().any(|l| l == loader), "{loaders:?}"),
            None => assert!(loaders.is_empty(), "{loaders:?}"),
        }
    }
    let route = Route::Find {
        site: Site::Modrinth,
        into: None,
        kind: ProjectType::Modpack,
    };
    let env = &bench.app.env;
    bench.app.pages.modrinth().arrive(&route, all, env);
    let (kind, _, games, _) = bench.app.pages.modrinth().chosen();
    assert_eq!(kind, Some(ProjectType::Modpack));
    assert!(games.is_empty());
}

async fn open_project(bench: &mut Bench) {
    let route = Route::Project {
        site: Site::Modrinth,
        id: "P".into(),
        into: None,
        install: false,
        version: None,
    };
    bench.run(Message::Go(route)).await;
    let project = from_value(json!({
        "id": "P", "slug": "sodium", "title": "Sodium", "project_type": "mod",
        "description": "Fast.", "body": "", "client_side": "required",
        "server_side": "unsupported", "downloads": 1, "followers": 1,
        "loaders": ["fabric", "forge"], "game_versions": ["1.21.1"]
    }))
    .unwrap();
    let version = |id: &str, game: &str, month: u32| {
        from_value(json!({
            "id": id, "version_number": id, "name": id, "version_type": "release",
            "game_versions": [game], "loaders": ["fabric"],
            "date_published": format!("2026-{month:02}-01T00:00:00Z"),
            "files": [{"filename": format!("{id}.jar"), "primary": true}]
        }))
        .unwrap()
    };
    let versions = vec![version("new", "1.21.1", 10), version("old", "1.21.1", 5)];
    let all = targets(bench);
    let env = &bench.app.env;
    bench.app.pages.project().show(project, versions, all, env);
}

fn file(project: &str, version: &str, month: u32) -> Installed {
    Installed {
        project: project.into(),
        version: version.into(),
        number: version.into(),
        date: format!("2026-{month:02}-01T00:00:00Z"),
        path: format!("/nowhere/mods/{version}.jar").into(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_that_is_there_is_not_offered_again() {
    let mut bench = Bench::new("{}");
    open_project(&mut bench).await;
    let page = |bench: &mut Bench, present| {
        let env = &bench.app.env;
        bench.app.pages.project().have(present, env);
        let (have, update) = bench.app.pages.project().offer();
        (have.map(str::to_string), update.map(str::to_string))
    };
    let some = |s: &str| Some(s.to_string());
    assert_eq!(page(&mut bench, vec![file("X", "new", 10)]), (None, None));
    let old = vec![file("P", "old", 5)];
    assert_eq!(page(&mut bench, old), (some("old"), some("new")));
    let new = vec![file("P", "new", 10)];
    assert_eq!(page(&mut bench, new), (some("new"), None));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_page_shows_the_install_and_can_stop_it() {
    let mut bench = Bench::new(r#"{ "mode": "dark" }"#);
    open_project(&mut bench).await;
    let env = &bench.app.env;
    bench
        .app
        .pages
        .project()
        .have(vec![file("P", "old", 5)], env);
    let size = iced::Size::new(1280.0, 800.0);
    let before = bench.picture(size).await;
    super::save(&before, "polish/installed");

    // Another project's job is not of this page
    let job = Job::online(
        "Installing Sodium",
        Changed::Library,
        |progress| async move {
            progress.stage("sodium-new.jar");
            progress.files(1, 3);
            std::future::pending().await
        },
    );
    let id = bench.app.env.tasks.add(job.about("P"));
    let _running = bench.app.env.tasks.next();
    tokio::task::yield_now().await;
    assert!(bench.app.env.tasks.about("X").is_none());
    let running = bench.picture(size).await;
    super::save(&running, "polish/installing");
    assert!(before != running);

    let stop = pages::Message::Project(ProjectMessage::StopJob(id));
    bench.run(Message::Page(stop)).await;
    // The task that was asked to stop has not told the window here
    let _ = bench.app.env.tasks.ended((id, None));
    let entry = bench.app.env.tasks.about("P").unwrap();
    assert_eq!(entry.state, State::Stopped);
    let dismiss = pages::Message::Project(ProjectMessage::DismissJob(id));
    bench.run(Message::Page(dismiss)).await;
    assert!(bench.app.env.tasks.about("P").is_none());
}
