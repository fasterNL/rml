use std::path::PathBuf;

use clap::{ArgAction, Command, CommandFactory, Parser};
use rmlib::core::config::PathOverrides;

use super::super::args::{TuiArgs, path_env};
use super::super::form::{Form, Kind, specs};
use crate::cli::Cli;

type Leaf = (Vec<String>, Vec<String>);

fn leaves(command: &Command, path: &mut Vec<String>, found: &mut Vec<Leaf>) {
    let subs: Vec<&Command> = command
        .get_subcommands()
        .filter(|c| c.get_name() != "help")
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
    let args = parse(&["content", "--instances", "~/mc", "--libs", "libs"]).unwrap();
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
