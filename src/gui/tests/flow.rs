//! What happens after what: jobs, games, questions and the end.

#[cfg(unix)]
use std::time::Duration;

use super::Bench;
use crate::gui::app::Message;
#[cfg(unix)]
use crate::gui::games::{Spec, State as GameState};
use crate::gui::pages::testing::LibraryMessage;
use crate::gui::route::{Route, Section};
use crate::gui::tasks::{Changed, Job, Queue, State};
use crate::gui::widgets::feedback::Kind;
use iced::futures::StreamExt;

fn write_instance(bench: &Bench, name: &str) -> std::path::PathBuf {
    let dir = bench.dir.path().join("instances").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("rml.json"), r#"{ "version_id": "1.21.1" }"#).unwrap();
    dir
}

#[tokio::test(flavor = "multi_thread")]
async fn the_library_is_read_filtered_and_sorted() {
    let mut bench = Bench::new("{}");
    for name in ["Zebra", "alpha", "Зима"] {
        write_instance(&bench, name);
    }
    bench.page(LibraryMessage::Reload).await;
    assert_eq!(bench.app.pages.library().names().len(), 3);
    let sort = LibraryMessage::Sort(Default::default());
    bench.page(sort).await;
    bench.page(LibraryMessage::Find("ЗИМА 1.21".into())).await;
    assert_eq!(bench.app.pages.library().names(), ["Зима"]);
    bench.page(LibraryMessage::Find("zeb vanilla".into())).await;
    assert_eq!(bench.app.pages.library().names(), ["Zebra"]);
    bench.page(LibraryMessage::Find("nothing".into())).await;
    assert!(bench.app.pages.library().names().is_empty());
    bench.page(LibraryMessage::ClearFilter).await;
    assert_eq!(bench.app.pages.library().names().len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_instance_is_deleted_only_after_its_name() {
    let mut bench = Bench::new("{}");
    let dir = write_instance(&bench, "Zebra");
    bench.page(LibraryMessage::Reload).await;
    let row = bench.app.pages.library().row("Zebra");
    bench.page(LibraryMessage::AskDelete(row)).await;
    bench.run(Message::Yes).await;
    assert!(dir.exists());
    bench.run(Message::Typed("zebra".into())).await;
    bench.run(Message::Yes).await;
    assert!(dir.exists());
    bench.run(Message::Typed("Zebra".into())).await;
    bench.run(Message::Yes).await;
    assert!(!dir.exists());
    // The job is done, told, and the list is new
    assert!(bench.app.confirm.is_none());
    assert!(bench.app.pages.library().names().is_empty());
    assert_eq!(bench.app.toasts[0].toast.kind, Kind::Success);
}

#[tokio::test(flavor = "multi_thread")]
async fn back_leads_to_where_the_user_was() {
    let mut bench = Bench::new("{}");
    let skins = Route::Section(Section::Skins);
    bench.run(Message::Go(skins.clone())).await;
    bench.run(Message::Go(skins)).await;
    bench.run(Message::Back).await;
    assert_eq!(bench.app.route, Route::Section(Section::Library));
    bench.run(Message::Back).await;
    assert_eq!(bench.app.route, Route::Section(Section::Library));
}

#[tokio::test(flavor = "multi_thread")]
async fn jobs_run_one_after_another_and_failures_stay() {
    let mut queue = Queue::default();
    let (go, wait) = tokio::sync::oneshot::channel::<()>();
    let first = queue.add(Job::online("a", Changed::Library, |_| async {
        let _ = wait.await;
        Err("no space left".into())
    }));
    let second = queue.add(Job::files("b", Changed::Library, || Ok("made".into())));
    let mut running = iced_runtime::task::into_stream(queue.next()).unwrap();
    assert!(iced_runtime::task::into_stream(queue.next()).is_none());
    assert_eq!(queue.get(second).unwrap().state, State::Waiting);
    go.send(()).unwrap();
    let Some(iced_runtime::Action::Output(ended)) = running.next().await else {
        panic!("the job did not end");
    };
    queue.ended(ended);
    let failed = State::Failed("no space left".into());
    assert_eq!(queue.get(first).unwrap().state, failed);
    assert!(iced_runtime::task::into_stream(queue.next()).is_some());
    assert_eq!(queue.get(second).unwrap().state, State::Running);
    // Work on files is not stopped half way
    queue.stop(second);
    assert_eq!(queue.get(second).unwrap().state, State::Running);
    assert!(!queue.idle());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_download_ends_and_the_next_starts() {
    let mut queue = Queue::default();
    let forever = |_| std::future::pending();
    let first = queue.add(Job::online("a", Changed::Library, forever));
    let second = queue.add(Job::online("b", Changed::Library, forever));
    let mut running = iced_runtime::task::into_stream(queue.next()).unwrap();
    queue.stop(second);
    assert_eq!(queue.get(second).unwrap().state, State::Stopped);
    queue.stop(first);
    let Some(iced_runtime::Action::Output(ended)) = running.next().await else {
        panic!("the job did not end");
    };
    queue.ended(ended);
    assert_eq!(queue.get(first).unwrap().state, State::Stopped);
    assert!(queue.idle());
    queue.clear_ended();
    assert_eq!(queue.entries().count(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_stops_downloads_and_keeps_waiting_changes() {
    let mut queue = Queue::default();
    let forever = |_| std::future::pending();
    let running = queue.add(Job::online("a", Changed::Library, forever));
    let change = queue.add(Job::files("b", Changed::Library, || Ok("made".into())));
    let download = queue.add(Job::online("c", Changed::Library, forever));
    let mut stream = iced_runtime::task::into_stream(queue.next()).unwrap();
    queue.stop_all();
    let Some(iced_runtime::Action::Output(ended)) = stream.next().await else {
        panic!("the job did not end");
    };
    queue.ended(ended);
    assert_eq!(queue.get(running).unwrap().state, State::Stopped);
    assert_eq!(queue.get(download).unwrap().state, State::Stopped);
    assert_eq!(queue.get(change).unwrap().state, State::Waiting);
    assert!(iced_runtime::task::into_stream(queue.next()).is_some());
    assert_eq!(queue.get(change).unwrap().state, State::Running);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_is_not_started_while_its_deletion_waits() {
    let mut bench = Bench::new("{}");
    write_instance(&bench, "Zebra");
    bench.page(LibraryMessage::Reload).await;
    let row = bench.app.pages.library().row("Zebra");
    let key = "instance Zebra".to_string();
    let job = Job::files("delete", Changed::Library, || Ok(String::new())).holds(key.clone());
    let id = bench.app.env.tasks.add(job);
    bench.page(LibraryMessage::Play(row, true)).await;
    assert!(!bench.app.env.games.is_active(&key));
    assert_eq!(bench.app.toasts[0].toast.kind, Kind::Warning);
    bench.app.env.tasks.stop(id);
    assert!(!bench.app.env.tasks.holds(&key));
}

/// Drives the application until `done`, as its window would.
#[cfg(unix)]
async fn until(
    bench: &mut Bench,
    task: iced::Task<Message>,
    done: impl Fn(&crate::gui::app::App) -> bool,
) -> iced::futures::stream::SelectAll<
    iced::futures::stream::BoxStream<'static, iced_runtime::Action<Message>>,
> {
    let mut streams = iced::futures::stream::SelectAll::new();
    streams.extend(iced_runtime::task::into_stream(task));
    let limit = tokio::time::Instant::now() + Duration::from_secs(20);
    while !done(&bench.app) {
        let next = tokio::time::timeout_at(limit, streams.next());
        let action = next.await.expect("in time").expect("something to do");
        if let iced_runtime::Action::Output(message) = action {
            let task = bench.app.update(message);
            streams.extend(iced_runtime::task::into_stream(task));
        }
    }
    streams
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn closing_asks_while_a_game_runs_and_ends_it() {
    let mut bench = Bench::new("{}");
    let script = "echo started; trap 'echo asked to end; exit 0' TERM; while :; do sleep 0.1; done";
    let games = &mut bench.app.env.games;
    games.program = Some(("sh", vec!["-c".into(), script.into()]));
    let spec = Spec::instance("Zebra", String::new(), true);
    let key = spec.key.clone();
    games.add(spec, None);
    let task = games.start(&key, std::time::Instant::now());
    let printed = |app: &crate::gui::app::App| !app.env.games.get(&key).unwrap().log.is_empty();
    let mut rest = until(&mut bench, task.map(Message::Game), printed).await;

    let _ = bench.app.update(Message::CloseAsked);
    assert!(bench.app.confirm.is_some());
    let _ = bench.app.update(Message::No);
    assert!(bench.app.env.games.is_active(&key));

    let _ = bench.app.update(Message::CloseAsked);
    let _ = bench.app.update(Message::Yes);
    assert!(bench.app.quitting);
    let mut left = false;
    while let Ok(Some(action)) = tokio::time::timeout(Duration::from_secs(20), rest.next()).await {
        match action {
            iced_runtime::Action::Output(message) => {
                let task = bench.app.update(message);
                rest.extend(iced_runtime::task::into_stream(task));
            }
            iced_runtime::Action::Exit => {
                left = true;
                break;
            }
            _ => {}
        }
    }
    assert!(left);
    let game = bench.app.env.games.get(&key).unwrap();
    assert_eq!(game.state, GameState::Ended(Ok(())));
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_game_that_fails_says_why_and_can_start_again() {
    let mut bench = Bench::new("{}");
    let script = "printf 'error: \\033[31mno Java\\033[0m\\n' >&2; exit 3";
    let program = ("sh", vec!["-c".to_string(), script.to_string()]);
    bench.app.env.games.program = Some(program);
    let spec = Spec::version("1.21.1");
    let key = spec.key.clone();
    bench.app.env.games.add(spec.clone(), None);
    let task = bench
        .app
        .env
        .games
        .start(&key, std::time::Instant::now())
        .map(Message::Game);
    bench.settle(task).await;
    let game = bench.app.env.games.get(&key).unwrap();
    assert!(matches!(game.state, GameState::Ended(Err(_))));
    let lines: Vec<&str> = game.log.lines().map(|l| l.text.as_str()).collect();
    assert_eq!(lines, ["error: no Java"]);
    // Not the page of the game, so it is told
    assert_eq!(bench.app.toasts[0].toast.kind, Kind::Error);
    bench.app.env.games.add(spec, None);
    assert!(bench.app.env.games.is_active(&key));
}

/// A server that runs is seen on every page, and one click away.
#[tokio::test]
async fn servers_that_run_are_in_the_bar() {
    use crate::gui::pages::{OwnServer, ServerWord};
    let server = |name: &str, state| OwnServer {
        name: name.into(),
        about: "paper 1.21.1 · 2 online".into(),
        state,
        icon: None,
    };
    let mut bench = Bench::new("{}");
    let wide = iced::Size::new(1280.0, 800.0);
    let none = bench.shoot("hosted-none", wide).await;
    let one = vec![server("Friends", ServerWord::Running)];
    bench.run(Message::Hosted(one)).await;
    let one = bench.shoot("hosted-one", wide).await;
    assert_ne!(none.as_raw(), one.as_raw());
    bench.run(Message::Tray(true)).await;
    let two = vec![
        server("Friends", ServerWord::Running),
        server("Beta 1.7.3", ServerWord::Starting),
    ];
    bench.run(Message::Hosted(two)).await;
    let small = iced::Size::new(960.0, 640.0);
    let two = bench.shoot("hosted-two", small).await;
    bench.run(Message::Hosted(Vec::new())).await;
    let ended = bench.shoot("hosted-ended", small).await;
    assert_ne!(two.as_raw(), ended.as_raw());
}

/// Two accounts of one name: only the chosen one has the mark.
#[tokio::test(flavor = "multi_thread")]
async fn the_account_menu_tells_accounts_of_one_name_apart() {
    use rmlib::extra::profiles::{DefaultAccount, ProfileKind};
    let mut bench = Bench::new(r#"{ "language": "ru" }"#);
    let accounts = vec![
        ("Musek".to_string(), ProfileKind::Ms),
        ("Musek".to_string(), ProfileKind::Ely),
    ];
    bench.app.account_menu = true;
    let mut pictures = Vec::new();
    for kind in [ProfileKind::Ms, ProfileKind::Ely] {
        let chosen = DefaultAccount::Profile {
            kind,
            username: "Musek".into(),
        };
        let message = Message::Accounts(accounts.clone(), Some(chosen));
        bench.run(message).await;
        let size = iced::Size::new(1280.0, 800.0);
        let name = format!("accounts-{}", pictures.len());
        pictures.push(bench.shoot(&name, size).await);
    }
    assert_ne!(pictures[0].as_raw(), pictures[1].as_raw());
}
