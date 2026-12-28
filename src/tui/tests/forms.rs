use std::path::PathBuf;

use clap::{ArgAction, Command, CommandFactory, Parser};
use ratatui::crossterm::event::KeyCode;
use rmlib::core::config::PathOverrides;

use super::super::args::{TuiArgs, path_env};
#[cfg(feature = "server")]
use super::super::form::secret_from;
use super::super::form::{Context, Form, Kind, Value, specs};
use super::super::suggest::Candidate;
use crate::cli::Cli;

type Leaf = (Vec<String>, Vec<String>);

fn leaves(command: &Command, path: &mut Vec<String>, found: &mut Vec<Leaf>) {
    let subs: Vec<&Command> = command
        .get_subcommands()
        .filter(|c| c.get_name() != "help" && !c.is_hide_set())
        .collect();
    if subs.is_empty() {
        let shown = |a: &&clap::Arg| {
            !matches!(
                a.get_action(),
                ArgAction::Help | ArgAction::HelpShort | ArgAction::HelpLong
            )
        };
        let args = command.get_arguments().filter(shown);
        found.push((path.clone(), args.map(|a| a.get_id().to_string()).collect()));
    }
    for sub in subs {
        path.push(sub.get_name().into());
        leaves(sub, path, found);
        path.pop();
    }
}

/// A value of the right type for this argument, whatever that is.
fn fill(form: &mut Form, id: &str) -> bool {
    let at = form.position(id).unwrap();
    if let Kind::Choice(values) = &form.spec.fields[at].kind {
        let first = values[0].0.clone();
        return form.set(id, &first);
    }
    for text in [
        "1", "sample", "1.21.1", "k=v", "1280x720", "true", "all", "2G", "ram",
    ] {
        if !form.set(id, text) {
            return false;
        }
        match form.build() {
            Err(e) if e.contains("invalid value") => {}
            _ => return true,
        }
    }
    false
}

/// The guarantee: what clap knows can be filled in, accepted by clap and sent.
#[test]
fn every_command_and_argument_can_be_expressed() {
    let mut cli = Cli::command();
    cli.build();
    let mut found = Vec::new();
    leaves(&cli, &mut Vec::new(), &mut found);
    found.retain(|(path, _)| path[..] != ["tui"]);
    let specs = specs();
    assert!(found.len() > 30, "{}", found.len());
    for (path, args) in found {
        let name = path.join(" ");
        let spec = specs
            .iter()
            .find(|s| s.path == path)
            .unwrap_or_else(|| panic!("no form for `rml {name}`"));
        for arg in &args {
            assert!(
                spec.fields.iter().any(|f| f.id == *arg),
                "`rml {name}` has no field for {arg}"
            );
        }
        let base = || {
            let mut form = Form::new(spec.clone());
            for field in spec.fields.iter().filter(|f| f.required) {
                assert!(fill(&mut form, &field.id), "`rml {name}`: {}", field.id);
            }
            form
        };
        // Some need another one, or one of a group
        let accepted = |form: &Form| {
            form.build().is_ok()
                || spec.fields.iter().any(|other| {
                    let mut form = form.clone();
                    fill(&mut form, &other.id) && form.build().is_ok()
                })
        };
        assert!(accepted(&base()), "`rml {name}`: {:?}", base().build());
        for arg in &args {
            if spec.fields.iter().any(|f| f.id == *arg && f.required) {
                continue;
            }
            let mut form = base();
            assert!(fill(&mut form, arg), "`rml {name}`: cannot fill {arg}");
            assert!(form.is_set(form.position(arg).unwrap()), "{name} {arg}");
            // One that conflicts with a required one goes without it
            let mut alone = Form::new(spec.clone());
            fill(&mut alone, arg);
            assert!(
                accepted(&form) || accepted(&alone),
                "`rml {name}` with {arg}: {:?}",
                form.build()
            );
        }
    }
    assert!(specs.iter().any(|s| s.path == ["completions"]));
}

#[test]
fn secrets_are_never_shown() {
    for spec in specs() {
        for field in spec.fields.iter().filter(|f| f.secret) {
            let mut form = Form::new(spec.clone());
            if !form.set(&field.id, "hunter2secret") {
                continue;
            }
            assert!(!form.preview().contains("hunter2"), "{}", form.preview());
            assert!(!format!("{form:?}").contains("hunter2"));
            if let Ok(run) = form.build() {
                assert!(!run.shown.contains("hunter2"), "{}", run.shown);
                assert!(!format!("{run:?}").contains("hunter2"));
                let given = |a: &std::ffi::OsString| a.to_string_lossy().contains("hunter2");
                // The form warns of what others can see
                assert_eq!(run.args.iter().any(given), form.exposes());
            }
        }
    }
}

#[test]
fn directories_come_from_flags_over_variables() {
    #[derive(Parser)]
    struct Line {
        #[command(flatten)]
        args: TuiArgs,
    }
    let parse = |args: &[&str]| Line::try_parse_from([&["rml"], args].concat()).map(|l| l.args);
    let args = parse(&[
        "content",
        "--instances",
        "~/mc",
        "--servers",
        "~/own",
        "--libs",
        "libs",
    ])
    .unwrap();
    let over = args.overrides(PathOverrides {
        libs: Some("/env/libs".into()),
        assets: Some("/env/assets".into()),
        ..Default::default()
    });
    let env = path_env(over);
    let of = |name: &str| env.iter().find(|e| e.0 == name).map(|e| e.1.clone());
    let instances = of("RML_INSTANCES_PATH").unwrap();
    assert!(instances.is_absolute() && instances.ends_with("mc"));
    assert!(!instances.to_string_lossy().contains('~'));
    assert!(of("RML_SERVERS_PATH").unwrap().ends_with("own"));
    let here = std::env::current_dir().unwrap().join("libs");
    assert_eq!(of("RML_LIBS_PATH"), Some(here));
    assert_eq!(of("RML_ASSETS_PATH"), Some(PathBuf::from("/env/assets")));
    assert_eq!(of("RML_AUTH_PATH"), None);

    assert!(parse(&["--instance-name", "a", "--game-path", "b"]).is_err());
    assert!(parse(&["--version-id", "a", "--game-path", "b"]).is_err());
    assert!(parse(&["nowhere"]).is_err());
    for old in ["instances", "mods", "search", "logs", "config"] {
        assert!(parse(&[old]).unwrap().screen.is_some());
    }
}

/// The form of `instance edit` for an instance with these settings.
fn editing(settings: &[(&'static str, &str)]) -> Form {
    let mut form = Form::of("instance edit").unwrap();
    form.prefill(&Context {
        instance: Some("fun".into()),
        settings: settings
            .iter()
            .map(|(id, v)| (*id, v.to_string()))
            .collect(),
        ..Context::default()
    });
    form
}

fn empty(form: &mut Form, id: &str) {
    let at = form.position(id).unwrap();
    form.values[at] = match form.values[at] {
        Value::Flag(_) => Value::Flag(false),
        Value::Optional(..) => Value::Optional(false, Default::default()),
        _ => Value::Text(Default::default()),
    };
}

#[test]
fn editing_starts_with_the_settings_and_sends_what_changed() {
    let stored = [
        ("version_id", "1.21.1"),
        ("ram", "6G"),
        ("username", "Musek"),
        ("jvm_args", "-Da=\"b c\" -Xss1M"),
        ("env", "A=1 'B=it'\\''s two'"),
    ];
    let args = |form: &Form| form.build().unwrap().args;
    let mut form = editing(&stored);
    for (id, value) in stored {
        let Value::Text(input) = &form.values[form.position(id).unwrap()] else {
            panic!("{id}");
        };
        assert_eq!(input.text(), value);
    }
    assert_eq!(args(&form), ["instance", "edit", "fun"]);

    form.set("ram", "8G");
    assert_eq!(args(&form), ["instance", "edit", "--ram=8G", "fun"]);

    // An emptied field goes back to the default
    empty(&mut form, "ram");
    empty(&mut form, "jvm_args");
    assert_eq!(
        args(&form),
        ["instance", "edit", "--unset=ram", "--unset=jvm-args", "fun"]
    );

    // The command only adds variables, so the list is written anew
    let mut form = editing(&stored);
    let at = form.position("env").unwrap();
    form.values[at] = Value::Text("'B=it'\\''s two'".into());
    assert_eq!(
        args(&form),
        ["instance", "edit", "--unset=env", "--env=B=it's two", "fun"]
    );
    assert!(!form.build().unwrap().shown.contains("two"));

    let mut form = editing(&stored);
    empty(&mut form, "version_id");
    assert!(form.build().unwrap_err().contains("--version"));
}

#[cfg(all(feature = "fabric", feature = "neoforge", feature = "ely"))]
#[test]
fn editing_can_change_the_loader_and_turn_ely_off() {
    let mut form = editing(&[
        ("version_id", "1.21.1"),
        ("fabric", "0.20.1"),
        ("ely", "true"),
    ]);
    empty(&mut form, "fabric");
    empty(&mut form, "ely");
    form.set("neoforge", "21.1.5");
    let args = form.build().unwrap().args;
    for word in ["--unset=loader", "--neoforge=21.1.5", "--unset=ely"] {
        assert!(args.contains(&word.into()), "{args:?}");
    }
}

#[cfg(all(feature = "fabric", feature = "quilt"))]
#[test]
fn editing_can_change_the_loader_to_quilt() {
    let mut form = editing(&[("version_id", "1.21.1"), ("fabric", "0.20.1")]);
    empty(&mut form, "fabric");
    form.set("quilt", "0.29.2");
    let args = form.build().unwrap().args;
    for word in ["--unset=loader", "--quilt=0.29.2"] {
        assert!(args.contains(&word.into()), "{args:?}");
    }
    let mut form = editing(&[("version_id", "1.21.1"), ("quilt", "0.29.2")]);
    empty(&mut form, "quilt");
    let args = form.build().unwrap().args;
    assert!(args.contains(&"--unset=loader".into()), "{args:?}");
}

#[cfg(all(feature = "fabric", feature = "forge"))]
#[test]
fn editing_can_change_the_loader_to_forge() {
    let mut form = editing(&[("version_id", "1.20.1"), ("fabric", "0.16.0")]);
    empty(&mut form, "fabric");
    form.set("forge", "47.4.32");
    let args = form.build().unwrap().args;
    for word in ["--unset=loader", "--forge=47.4.32"] {
        assert!(args.contains(&word.into()), "{args:?}");
    }
    let mut form = editing(&[("version_id", "1.20.1"), ("forge", "47.4.32")]);
    empty(&mut form, "forge");
    let args = form.build().unwrap().args;
    assert!(args.contains(&"--unset=loader".into()), "{args:?}");
}

/// What is stored in `rml.json` can be changed here, so a new setting needs an option.
#[test]
fn every_setting_of_an_instance_can_be_edited() {
    let form = editing(&[]);
    let ours = |field: &&str| match *field {
        // An instance is its own game directory
        "game_path" => false,
        "ely" => cfg!(feature = "ely"),
        "fabric" => cfg!(feature = "fabric"),
        "quilt" => cfg!(feature = "quilt"),
        "neoforge" => cfg!(feature = "neoforge"),
        "forge" => cfg!(feature = "forge"),
        _ => true,
    };
    // Named by the library, so that one it learns is not forgotten here
    let known = format!("{:?}", rmlib::extra::profiles::InstanceConfig::default());
    let fields: Vec<&str> = known
        .split([' ', '{', ','])
        .filter_map(|word| word.strip_suffix(':'))
        .collect();
    assert!(fields.len() >= 18, "{known}");
    let extras = ["wrapper", "env", "window"];
    for field in fields.into_iter().chain(extras).filter(|f| ours(f)) {
        assert!(form.position(field).is_some(), "{field}");
    }

    let mut form = editing(&[
        ("betafix", "true"),
        ("window", "800x600"),
        ("spawn_path", "./"),
    ]);
    empty(&mut form, "betafix");
    empty(&mut form, "spawn_path");
    form.set("window", "1280x720");
    form.set("libs", "/srv/libs");
    let args = form.build().unwrap().args;
    for word in [
        "--unset=betafix",
        "--unset=spawn-path",
        "--window=1280x720",
        "--libs=/srv/libs",
    ] {
        assert!(args.contains(&word.into()), "{args:?}");
    }
    assert_eq!(args.len(), 7, "{args:?}");
}

#[tokio::test]
async fn a_run_takes_files_for_the_selection() {
    use super::super::tasks::suggest;

    for context in [
        Context {
            version: Some("1.21.1".into()),
            ..Context::default()
        },
        Context {
            instance: Some("fun".into()),
            ..Context::default()
        },
    ] {
        let mut form = Form::of("run").unwrap();
        form.prefill(&context);
        assert!(form.set("jar", "~/patched.jar"));
        assert!(form.set("version_json", "/srv/my.json"));
        let args = form.build().unwrap().args;
        let jar = musutils::fs::expand("~/patched.jar");
        for word in [
            format!("--jar={}", jar.display()),
            "--version-json=/srv/my.json".into(),
        ] {
            assert!(args.contains(&word.into()), "{args:?}");
        }
    }
    // A JSON alone needs no version
    let mut form = Form::of("run").unwrap();
    form.set("version_json", "my.json");
    assert_eq!(
        form.build().unwrap().args,
        ["run", "--version-json=my.json"]
    );

    let temp = tempfile::tempdir().unwrap();
    std::fs::create_dir(temp.path().join("in")).unwrap();
    for name in ["a.jar", "a.json", "a.txt"] {
        std::fs::write(temp.path().join(name), "").unwrap();
    }
    let typed = format!("{}/", temp.path().display());
    for (id, file) in [("jar", "a.jar"), ("version_json", "a.json")] {
        let mut form = Form::of("run").unwrap();
        form.at = form.position(id).unwrap();
        assert!(!form.spec.fields[form.at].help.is_empty());
        form.paste(&typed);
        let found = suggest::find(form.ask(None, true).unwrap()).await;
        let found: Vec<String> = found.into_iter().map(|c| c.value).collect();
        assert_eq!(found, [format!("{typed}in/"), format!("{typed}{file}")]);
    }
}

#[cfg(feature = "server")]
#[test]
fn servers_ask_in_a_terminal_and_before_they_lose_something() {
    let form = |path: &str| {
        let mut form = Form::of(path).unwrap_or_else(|| panic!("{path}"));
        for (id, text) in [
            ("name", "my"),
            ("version_id", "1.21.1"),
            ("command", "list"),
            ("archive", "a.mrpack"),
        ] {
            form.set(id, text);
        }
        form
    };
    // Only the interface to it is for people
    assert!(Form::of("server host").is_none());
    for (path, terminal, asks) in [
        ("server create", true, false),
        ("server adopt", true, false),
        ("server install", true, false),
        ("server console", true, false),
        ("server start", false, false),
        ("server stop", false, false),
        ("server send", false, false),
        ("server delete", false, true),
    ] {
        let mut form = form(path);
        assert_eq!(form.build().unwrap().terminal, terminal, "{path}");
        assert_eq!(form.confirm().is_some(), asks, "{path}");
    }
    let mut force = form("server stop");
    force.set("force", "true");
    assert!(force.confirm().is_some());
    // It would ask nobody
    let mut delete = form("server delete");
    delete.confirm();
    assert!(delete.build().unwrap().args.contains(&"--yes".into()));
}

#[cfg(feature = "server")]
#[test]
fn server_forms_ask_and_hide_secrets() {
    let form = |path: &str, values: &[(&str, &str)]| {
        let mut form = Form::of(path).unwrap();
        for (id, value) in values {
            assert!(form.set(id, value), "{path} {id}");
        }
        form
    };
    for (path, values, asks) in [
        ("server players", vec![("name", "my")], false),
        (
            "server players",
            vec![("name", "my"), ("action", "kick")],
            false,
        ),
        (
            "server players",
            vec![("name", "my"), ("action", "ban")],
            true,
        ),
        (
            "server players",
            vec![("name", "my"), ("action", "op")],
            true,
        ),
        ("server restore", vec![("name", "my")], true),
        ("server backup", vec![("name", "my")], false),
        (
            "server edit",
            vec![("name", "my"), ("version_id", "1.21")],
            true,
        ),
        (
            "server datapack remove",
            vec![("name", "my"), ("pack", "a")],
            true,
        ),
    ] {
        let mut built = form(path, &values);
        assert_eq!(built.confirm().is_some(), asks, "{path} {values:?}");
    }
    let mut restore = form("server restore", &[("name", "my")]);
    restore.confirm();
    assert!(restore.flag("yes"));

    let edit = form(
        "server edit",
        &[("name", "my"), ("set", "rcon.password=hunter2")],
    );
    assert!(!edit.preview().contains("hunter2"), "{}", edit.preview());
    assert!(!edit.exposes());
    let command = edit.build().unwrap();
    assert_eq!(command.stdin.as_deref(), Some("hunter2"));
    assert!(!command.shown.contains("hunter2"), "{}", command.shown);
    let args: Vec<_> = command.args.iter().map(|a| a.to_string_lossy()).collect();
    assert!(
        args.contains(&"--set-stdin=rcon.password".into()),
        "{args:?}"
    );
    assert!(args.iter().all(|a| !a.contains("hunter2")));

    let create = form(
        "server create",
        &[
            ("name", "my"),
            ("version_id", "1.21"),
            ("set", "rcon.password=hunter2"),
        ],
    );
    assert!(create.exposes());
    assert!(!create.preview().contains("hunter2"));
    assert_eq!(secret_from("motd=a rcon.password=hunter2"), Some(21));
    assert_eq!(secret_from("motd=a"), None);
}

fn words(form: &Form) -> Vec<String> {
    let args = form.build().unwrap().args;
    args.iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect()
}

fn icons(form: &mut Form) {
    form.at = form.position("icon").unwrap();
    assert!(form.ask(None, true).is_some());
    let found = ["chest", "grass", "unknown"];
    form.suggested(found.map(|n| Candidate::new(n, "")).to_vec());
}

#[test]
fn every_icon_can_be_chosen_over_the_stored_one() {
    let mut form = editing(&[("icon", "grass")]);
    icons(&mut form);
    let listed: Vec<String> = form.suggestions().0.into_iter().map(|c| c.value).collect();
    assert_eq!(listed, ["chest", "grass", "unknown"]);

    // The next one after the stored
    form.key(KeyCode::Tab.into(), 5);
    assert_eq!(words(&form), ["instance", "edit", "--icon=unknown", "fun"]);

    empty(&mut form, "icon");
    assert_eq!(words(&form), ["instance", "edit", "--unset=icon", "fun"]);
}

#[cfg(feature = "server")]
#[test]
fn a_server_form_starts_with_the_icon_of_the_server() {
    let mut form = Form::of("server edit").unwrap();
    form.prefill(&Context {
        server: Some("my".into()),
        server_icon: Some("grass".into()),
        ..Context::default()
    });
    assert_eq!(form.value("icon").as_deref(), Some("grass"));
    assert_eq!(words(&form), ["server", "edit", "my"]);
    empty(&mut form, "icon");
    assert_eq!(words(&form), ["server", "edit", "--unset=icon", "my"]);
}

#[cfg(feature = "server")]
#[test]
fn a_server_form_sends_only_another_core_or_build() {
    let mut form = Form::of("server edit").unwrap();
    form.prefill(&Context {
        server: Some("my".into()),
        server_core: Some(("1.21.1".into(), "paper".into(), Some("133".into()))),
        ..Context::default()
    });
    assert_eq!(form.value("core").as_deref(), Some("paper"));
    assert_eq!(words(&form), ["server", "edit", "my"]);
    assert!(form.confirm().is_none());

    // The builds are those of the version of the server
    form.at = form.position("core_version").unwrap();
    assert_eq!(form.ask(None, true).unwrap().about, "paper 1.21.1");

    // The stored build goes with the stored core
    form.at = form.position("core").unwrap();
    form.key(KeyCode::Right.into(), 5);
    assert_eq!(form.value("core").as_deref(), Some("purpur"));
    assert_eq!(form.value("core_version"), None);
    assert_eq!(words(&form), ["server", "edit", "--core=purpur", "my"]);
    let question = form.clone().confirm().unwrap();
    assert!(question.iter().any(|l| l.contains("--core=purpur")));
    form.key(KeyCode::Left.into(), 5);
    assert_eq!(form.value("core_version").as_deref(), Some("133"));
    assert_eq!(words(&form), ["server", "edit", "my"]);

    form.set("core_version", "132");
    assert_eq!(words(&form), ["server", "edit", "--core-version=132", "my"]);
    assert!(form.confirm().is_some());
}

#[cfg(feature = "server")]
#[test]
fn installing_into_a_server_asks_and_takes_its_name() {
    let context = Context {
        content_server: Some(("my".into(), "mods")),
        instance: Some("fun".into()),
        game_dir: Some("/games/fun".into()),
        version: Some("1.21.1".into()),
        ..Context::default()
    };
    for path in [
        "modrinth install",
        "resman mods upgrade",
        "resman mods list",
    ] {
        let mut form = Form::of(path).unwrap();
        form.prefill(&context);
        assert_eq!(form.value("server").as_deref(), Some("my"), "{path}");
        for id in ["game_path", "minecraft_version", "instance"] {
            assert_eq!(form.value(id), None, "{path} {id}");
        }
    }
    let mut install = Form::of("modrinth install").unwrap();
    install.set("targets", "lithium");
    assert!(install.confirm().is_none());
    assert!(!install.flag("yes"));
    install.set("server", "my");
    assert!(install.confirm().is_some());
    assert!(install.build().unwrap().args.contains(&"--yes".into()));
}

#[cfg(feature = "modrinth")]
#[test]
fn modpack_commands_take_the_instance_and_ask_below_their_plan() {
    let context = Context {
        instance: Some("fun".into()),
        ..Context::default()
    };
    for path in ["instance upgrade", "instance repair"] {
        let mut form = Form::of(path).unwrap();
        form.prefill(&context);
        assert_eq!(form.value("name").as_deref(), Some("fun"), "{path}");
        form.set("archive", "/packs/new.mrpack");
        // The command shows its plan and asks by itself
        assert!(form.build().unwrap().terminal, "{path}");
        assert!(form.confirm().is_none(), "{path}");
        assert!(!form.flag("yes"), "{path}");
        form.set("check", "true");
        assert!(!form.build().unwrap().terminal, "{path}");
        assert!(form.confirm().is_none(), "{path}");
        form.set("check", "false");
        form.set("yes", "true");
        assert!(!form.build().unwrap().terminal, "{path}");
        assert!(form.confirm().is_some(), "{path}");
    }
}

#[cfg(feature = "server")]
#[test]
fn builds_are_asked_for_the_core_of_the_selected_server() {
    let context = Context {
        server: Some("my".into()),
        server_core: Some(("1.21.1".into(), "paper".into(), None)),
        ..Context::default()
    };
    let mut form = Form::of("server builds").unwrap();
    form.prefill(&context);
    assert_eq!(form.value("version_id").as_deref(), Some("1.21.1"));
    assert_eq!(form.value("core").as_deref(), Some("paper"));
}

#[test]
fn an_offline_name_never_fills_in_a_saved_profile() {
    let value = |provider, path: &str, id: &str| {
        let context = Context {
            account: Some((provider, "Steve".into())),
            ..Context::default()
        };
        let mut form = Form::of(path).unwrap();
        form.prefill(&context);
        form.value(id)
    };
    for path in ["profiles delete", "profiles show", "profiles set-default"] {
        assert_eq!(value("offline", path, "name"), None, "{path}");
        assert_eq!(value("ms", path, "name").as_deref(), Some("Steve"));
    }
    let name = value("offline", "profiles remove-offline", "name");
    assert_eq!(name.as_deref(), Some("Steve"));
    assert_eq!(value("ms", "profiles remove-offline", "name"), None);
}
