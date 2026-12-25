//! Every command of the CLI as a form, made from its clap definition, so that a
//! new command or argument is here without a line written for it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use clap::{ArgAction, CommandFactory};
use clap_complete::engine::ArgValueCompleter;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rmlib::core::run::split_args;
use rmlib::extra::modrinth::compatible_loaders;

use super::input::Input;
use super::suggest::{Completer, Suggest};

pub const HIDDEN: &str = "••••";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Given or not.
    Flag,
    /// Given so many times.
    Count,
    /// One of these values, each with its help.
    Choice(Vec<(String, String)>),
    Text,
    /// May be given without a value.
    Optional,
    /// Several values.
    Many,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub id: String,
    long: Option<String>,
    short: Option<char>,
    /// How the field is called on screen: `--name` or `NAME`.
    pub label: String,
    pub help: String,
    pub kind: Kind,
    pub required: bool,
    pub default: String,
    /// Not shown, and kept out of the arguments where the command allows it.
    pub secret: bool,
    /// The value is a path: a leading `~` is expanded, as a shell would.
    pub path: bool,
    /// It has to be a directory.
    pub directory: bool,
    /// The values it can have, where [`Kind`] does not hold them.
    pub values: Vec<(String, String)>,
    pub completer: Option<Completer>,
    /// Every value takes the option again (`--env A=1 --env B=2`).
    append: bool,
    /// How many words of the command come before it.
    level: usize,
    pub conflicts: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Spec {
    /// The words after `rml`; empty for the options of `rml` itself.
    pub path: Vec<String>,
    pub about: String,
    pub fields: Vec<Field>,
}

impl Spec {
    pub fn title(&self) -> String {
        if self.path.is_empty() {
            "--version".into()
        } else {
            self.path.join(" ")
        }
    }
}

const SECRETS: &[&str] = &["token", "passwd", "password", "key", "cookie", "secret"];

fn field(command: &clap::Command, arg: &clap::Arg, level: usize) -> Field {
    let id = arg.get_id().to_string();
    let positional = arg.is_positional();
    let names = arg.get_value_names().unwrap_or_default();
    let name = names
        .first()
        .map_or_else(|| id.to_uppercase(), |n| n.to_string());
    let label = match (arg.get_long(), arg.get_short()) {
        (Some(long), _) => format!("--{long}"),
        (None, Some(short)) => format!("-{short}"),
        (None, None) => name.trim_matches(['<', '>']).to_string(),
    };
    let range = arg.get_num_args().unwrap_or_else(|| 1.into());
    let append = matches!(arg.get_action(), ArgAction::Append);
    let values: Vec<(String, String)> = arg
        .get_possible_values()
        .iter()
        .filter(|v| !v.is_hide_set())
        .map(|v| {
            let help = v.get_help().map(|h| h.to_string()).unwrap_or_default();
            (v.get_name().to_string(), help)
        })
        .collect();
    let many = values.clone();
    let mut help = arg
        .get_long_help()
        .or_else(|| arg.get_help())
        .map(|h| h.to_string())
        .unwrap_or_default();
    let kind = match arg.get_action() {
        ArgAction::SetTrue | ArgAction::SetFalse => Kind::Flag,
        ArgAction::Count => Kind::Count,
        _ if append || range.max_values() > 1 => {
            let names: Vec<&str> = values.iter().map(|v| v.0.as_str()).collect();
            if !names.is_empty() {
                help = format!("{help} [{}]", names.join(", "));
            }
            Kind::Many
        }
        _ if !values.is_empty() => Kind::Choice(values),
        _ if range.min_values() == 0 => Kind::Optional,
        _ => Kind::Text,
    };
    let known = if kind == Kind::Many { many } else { Vec::new() };
    let default: Vec<String> = arg
        .get_default_values()
        .iter()
        .map(|v| v.to_string_lossy().into_owned())
        .collect();
    // `key` of `config set` names a directory: it is one of a few known words
    let secret = matches!(kind, Kind::Text | Kind::Optional) && SECRETS.contains(&id.as_str());
    Field {
        long: (!positional)
            .then(|| arg.get_long().map(str::to_string))
            .flatten(),
        short: (!positional).then(|| arg.get_short()).flatten(),
        label,
        help,
        required: arg.is_required_set(),
        default: if kind == Kind::Flag {
            String::new()
        } else {
            default.join(", ")
        },
        secret,
        path: arg.get_value_parser().type_id() == std::any::TypeId::of::<PathBuf>(),
        directory: name == "DIR",
        values: known,
        completer: arg.get::<ArgValueCompleter>().cloned().map(Completer),
        append,
        level,
        conflicts: command
            .get_arg_conflicts_with(arg)
            .iter()
            .map(|other| other.get_id().to_string())
            .collect(),
        id,
        kind,
    }
}

fn own_fields(command: &clap::Command, level: usize, globals: bool) -> Vec<Field> {
    let shown = |arg: &&clap::Arg| {
        !matches!(
            arg.get_action(),
            ArgAction::Help | ArgAction::HelpShort | ArgAction::HelpLong | ArgAction::Version
        ) && (globals || !arg.is_global_set())
    };
    command
        .get_arguments()
        .filter(shown)
        .map(|arg| field(command, arg, level))
        .collect()
}

fn walk(command: &clap::Command, path: &mut Vec<String>, outer: &[Field], out: &mut Vec<Spec>) {
    let children: Vec<&clap::Command> = command
        .get_subcommands()
        .filter(|c| c.get_name() != "help" && !c.is_hide_set())
        .collect();
    let leaf = children.is_empty();
    let mut fields = outer.to_vec();
    // The global ones of a group come again with each of its commands
    fields.extend(own_fields(command, path.len(), leaf || path.is_empty()));
    let about = || {
        let about = command.get_about().or_else(|| command.get_long_about());
        about.map(|a| a.to_string()).unwrap_or_default()
    };
    if leaf {
        // Required first, then as the command declares them
        fields.sort_by_key(|f| !f.required);
        out.push(Spec {
            path: path.clone(),
            about: about(),
            fields,
        });
        return;
    }
    if path.is_empty() {
        // The options of `rml` itself end it: they belong to no command
        out.push(Spec {
            path: Vec::new(),
            about: "Show versions and enabled modules".into(),
            fields: std::mem::take(&mut fields),
        });
    }
    for child in children {
        path.push(child.get_name().to_string());
        walk(child, path, &fields, out);
        path.pop();
    }
}

/// Every command that can be run, with all its arguments.
pub fn specs() -> Vec<Spec> {
    let mut root = crate::cli::Cli::command();
    root.build();
    let mut out = Vec::new();
    walk(&root, &mut Vec::new(), &[], &mut out);
    // The interface does not run itself
    out.retain(|spec| spec.path != ["tui"]);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Flag(bool),
    Choice(Option<usize>),
    Text(Input),
    /// Whether it is given, and with what.
    Optional(bool, Input),
}

/// What the interface knows, to fill in the arguments that ask for it.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub instance: Option<String>,
    pub game_dir: Option<PathBuf>,
    pub version: Option<String>,
    pub loader: Option<String>,
    /// The selected file, with the word of its command group (`mods`).
    pub file: Option<(&'static str, PathBuf)>,
    pub world: Option<String>,
    pub project: Option<String>,
    pub skin: Option<String>,
    pub runtime: Option<String>,
    /// Provider and name of the selected account.
    pub account: Option<(&'static str, String)>,
    /// Settings of the instance by the arguments of `instance edit`.
    pub settings: Vec<(&'static str, String)>,
    /// The selected server of one's own.
    #[cfg(feature = "server")]
    pub server: Option<String>,
    /// The server whose mods or plugins are looked at, and which of the two.
    #[cfg(feature = "server")]
    pub content_server: Option<(String, &'static str)>,
    /// The icon chosen for it.
    #[cfg(feature = "server")]
    pub server_icon: Option<String>,
    /// Its Minecraft version, core and installed build.
    #[cfg(feature = "server")]
    pub server_core: Option<(String, String, Option<String>)>,
}

/// Arguments of `instance edit` with the word that `--unset` has for them.
const UNSET: &[(&str, &str)] = &[
    ("fabric", "loader"),
    ("quilt", "loader"),
    ("neoforge", "loader"),
    ("ram", "ram"),
    ("java", "java"),
    ("profile", "profile"),
    ("username", "username"),
    ("ely", "ely"),
    ("jvm_args", "jvm-args"),
    ("game_args", "game-args"),
    ("backup_worlds", "backup-worlds"),
    ("wrapper", "wrapper"),
    ("env", "env"),
    ("window", "window"),
    ("betafix", "betafix"),
    ("spawn_path", "spawn-path"),
    ("versions", "versions"),
    ("assets", "assets"),
    ("libs", "libs"),
    ("auth_path", "auth-path"),
    ("icon", "icon"),
];

#[derive(Debug, Clone)]
pub struct Form {
    pub spec: Spec,
    pub values: Vec<Value>,
    /// What is stored already, for a form that edits: only differences are sent.
    stored: Option<Vec<Value>>,
    pub suggest: Suggest,
    /// Version and core of the server that is edited, for what its fields leave out.
    pub server: Option<(String, String)>,
    pub at: usize,
    pub error: Option<String>,
}

/// A command ready to run as a child `rml`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Invocation {
    pub args: Vec<OsString>,
    /// The command line with secrets hidden.
    pub shown: String,
    pub env: Vec<(&'static str, String)>,
    /// A line for the standard input.
    pub stdin: Option<String>,
    /// It asks questions or draws on the terminal, so it gets the whole screen.
    pub terminal: bool,
}

/// Without what may be secret.
impl std::fmt::Debug for Invocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Invocation({})", self.shown)
    }
}

pub fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "-_=./:,@+%~•".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

impl Invocation {
    /// A command without secrets, written by the interface itself.
    pub fn new<S: Into<OsString>>(args: impl IntoIterator<Item = S>) -> Self {
        let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
        let words: Vec<String> = args.iter().map(|a| quoted(&a.to_string_lossy())).collect();
        let shown = format!("rml {}", words.join(" "));
        Self {
            shown: super::text::sanitize(&shown),
            args,
            ..Self::default()
        }
    }

    pub fn on_terminal(mut self) -> Self {
        self.terminal = true;
        self
    }
}

/// What clap has to say about the arguments, in a few words.
pub fn check(args: &[OsString]) -> Result<(), String> {
    let words = std::iter::once(OsString::from("rml")).chain(args.iter().cloned());
    let Err(error) = crate::cli::Cli::command().try_get_matches_from(words) else {
        return Ok(());
    };
    let text = error.to_string();
    let lines: Vec<&str> = text
        .lines()
        .take_while(|l| !l.starts_with("Usage:") && !l.starts_with("For more"))
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let text = lines.join(" ");
    Err(text.strip_prefix("error: ").unwrap_or(&text).to_string())
}

impl Form {
    pub fn new(spec: Spec) -> Self {
        let values = spec
            .fields
            .iter()
            .map(|f| match f.kind {
                // `rml` alone has nothing else to do
                Kind::Flag => Value::Flag(spec.path.is_empty()),
                Kind::Choice(_) => Value::Choice(None),
                Kind::Optional => Value::Optional(false, Input::default()),
                Kind::Count | Kind::Text | Kind::Many => Value::Text(Input::default()),
            })
            .collect();
        Self {
            spec,
            values,
            stored: None,
            suggest: Suggest::default(),
            server: None,
            at: 0,
            error: None,
        }
    }

    /// The form of the command at `path`, if this build has it.
    pub fn of(path: &str) -> Option<Self> {
        let spec = specs().into_iter().find(|s| s.title() == path)?;
        Some(Self::new(spec))
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.spec.fields.iter().position(|f| f.id == id)
    }

    /// Fills in the argument `id`; whether the command has it.
    pub fn set(&mut self, id: &str, text: &str) -> bool {
        let Some(at) = self.position(id) else {
            return false;
        };
        let many = self.spec.fields[at].kind == Kind::Many;
        match &mut self.values[at] {
            Value::Flag(on) => *on = text != "false",
            Value::Choice(chosen) => {
                if let Kind::Choice(values) = &self.spec.fields[at].kind {
                    *chosen = values.iter().position(|v| v.0 == text);
                    return chosen.is_some();
                }
            }
            Value::Text(input) => *input = if many { quoted(text) } else { text.into() }.into(),
            Value::Optional(on, input) => {
                *on = true;
                *input = text.into();
            }
        }
        true
    }

    /// Fills in the loaders: an argument that takes several gets all of them.
    pub fn set_loaders(&mut self, loaders: &str) {
        let Some(at) = self.position("loader") else {
            return;
        };
        match &mut self.values[at] {
            Value::Text(input) if self.spec.fields[at].kind == Kind::Many => {
                *input = loaders.into();
            }
            _ => {
                self.set("loader", loaders.split(' ').next().unwrap_or(""));
            }
        }
    }

    /// Fills in the stored settings, given as they are typed.
    fn load(&mut self, settings: &[(&'static str, String)]) {
        for (id, text) in settings {
            let Some(at) = self.position(id) else {
                continue;
            };
            match &mut self.values[at] {
                // Several values are quoted already
                Value::Text(input) => *input = text.clone().into(),
                _ => {
                    self.set(id, text);
                }
            }
        }
        self.stored = Some(self.values.clone());
    }

    /// Whether the field still says what is stored.
    fn unchanged(&self, at: usize) -> bool {
        let id = self.spec.fields[at].id.as_str();
        let setting =
            matches!(id, "version_id" | "core" | "core_version") || UNSET.iter().any(|u| u.0 == id);
        let Some(stored) = self.stored.as_ref().filter(|_| setting) else {
            return false;
        };
        match (&stored[at], &self.values[at]) {
            (Value::Flag(a), Value::Flag(b)) => a == b,
            (Value::Choice(a), Value::Choice(b)) => a == b,
            (Value::Text(a), Value::Text(b)) => a.text() == b.text(),
            (Value::Optional(a, x), Value::Optional(b, y)) => a == b && x.text() == y.text(),
            _ => false,
        }
    }

    /// The word for `--unset` if a stored value has to go: the field was emptied, or
    /// it is a list, to which the command would only add.
    fn unset(&self, at: usize) -> Result<Option<&'static str>, String> {
        let field = &self.spec.fields[at];
        if self.stored.is_none() || self.unchanged(at) {
            return Ok(None);
        }
        let emptied = !self.is_set(at);
        if emptied && field.id == "version_id" {
            return Err(format!("{}: an instance needs a version", field.label));
        }
        let word = UNSET.iter().find(|u| u.0 == field.id).map(|u| u.1);
        Ok(word.filter(|_| emptied || field.kind == Kind::Many))
    }

    /// Fills in what the context tells, never two arguments that exclude each other.
    pub fn prefill(&mut self, context: &Context) {
        let path: Vec<&str> = self.spec.path.iter().map(String::as_str).collect();
        let dir = context.game_dir.as_deref().and_then(Path::to_str);
        let file = context
            .file
            .as_ref()
            .filter(|(group, _)| path.get(1) == Some(group))
            .and_then(|(_, file)| file.to_str());
        let instance = context.instance.as_deref();
        let version = context.version.as_deref();
        let loader = context.loader.as_deref();
        let mut wanted: Vec<(&str, Option<&str>)> = Vec::new();
        match path[..] {
            // These make something new
            ["instance", "create" | "import" | "install"] | [] => {}
            #[cfg(feature = "server")]
            ["server", "install"] => {}
            ["instance", ..] => wanted.extend([("name", instance), ("src", instance)]),
            ["modrinth", ..] => wanted.extend([
                ("id_or_slug", context.project.as_deref()),
                ("ids_or_slugs", context.project.as_deref()),
                ("targets", context.project.as_deref()),
                ("project_id", context.project.as_deref()),
                ("game_path", dir),
                ("game_version", version),
                ("loader", loader),
                ("world", context.world.as_deref()),
            ]),
            ["run"] => {
                wanted.push(("instance_name", instance));
                if instance.is_none() {
                    wanted.extend([("target", version), ("game_path", dir)]);
                }
            }
            ["java", ..] => wanted.push(("name", context.runtime.as_deref())),
            ["profiles", action, ..] => {
                if let Some((provider, name)) = &context.account {
                    // An offline name is no saved profile: with the default provider
                    // the command would take another account of the same name
                    match (*provider == "offline", action) {
                        (true, "remove-offline") => wanted.push(("name", Some(name))),
                        (true, _) | (false, "remove-offline" | "add-offline") => {}
                        (false, _) => {
                            wanted.extend([("provider", Some(*provider)), ("name", Some(name))]);
                        }
                    }
                }
            }
            ["ely", ..] => wanted.push(("id", context.skin.as_deref())),
            ["config", ..] | ["login", ..] => {}
            ["server", "create"] => {}
            #[cfg(feature = "server")]
            ["server", "builds"] => {
                if let Some((version, core, _)) = &context.server_core {
                    wanted.extend([("version_id", Some(&**version)), ("core", Some(&**core))]);
                }
            }
            #[cfg(feature = "server")]
            ["server", ..] => wanted.push(("name", context.server.as_deref())),
            _ => {
                if path.get(1) == Some(&"screenshots") {
                    let shot = file.and_then(|f| Path::new(f).file_name()?.to_str());
                    wanted.extend([("name", shot), ("names", shot)]);
                }
                wanted.extend([
                    ("instance_name", instance),
                    ("instance", instance),
                    ("file", file),
                    ("world", context.world.as_deref()),
                    ("version_id", version),
                    ("game_version", version),
                    ("loader", loader),
                ]);
                if instance.is_none()
                    || !["instance_name", "instance"]
                        .iter()
                        .any(|id| self.position(id).is_some())
                {
                    wanted.push(("game_path", dir));
                }
            }
        }
        // First, so that what it excludes is left out
        #[cfg(feature = "server")]
        {
            let chosen = context.content_server.as_ref();
            let server = match path[..] {
                ["modrinth", "install" | "install-version"] => chosen.map(|c| &c.0),
                ["resman", "mods", ..] => chosen.filter(|c| c.1 == "mods").map(|c| &c.0),
                ["resman", "plugins", ..] => chosen
                    .filter(|c| c.1 == "plugins")
                    .map(|c| &c.0)
                    .or(context.server.as_ref()),
                _ => None,
            };
            if let Some(server) = server {
                wanted.retain(|(id, _)| !matches!(*id, "instance" | "instance_name"));
                wanted.insert(0, ("server", Some(server)));
            }
        }
        let edits = path == ["instance", "edit"] && instance.is_some();
        #[cfg(feature = "server")]
        let server = path == ["server", "edit"] && context.server.is_some();
        for (id, value) in wanted {
            let (Some(value), Some(at)) = (value, self.position(id)) else {
                continue;
            };
            let conflicts = &self.spec.fields[at].conflicts;
            let taken = (0..self.values.len()).any(|other| {
                self.is_set(other)
                    && (conflicts.contains(&self.spec.fields[other].id)
                        || self.spec.fields[other]
                            .conflicts
                            .contains(&self.spec.fields[at].id))
            });
            if !taken && id == "loader" {
                self.set_loaders(&compatible_loaders(value).join(" "));
            } else if !taken {
                self.set(id, value);
            }
        }
        // Start where something is missing
        self.at = (0..self.values.len())
            .find(|&i| self.spec.fields[i].required && !self.is_set(i))
            // The name is known: at the first setting
            .unwrap_or(usize::from(edits));
        if edits {
            self.load(&context.settings);
        }
        #[cfg(feature = "server")]
        if server {
            let mut stored = Vec::new();
            if let Some(icon) = &context.server_icon {
                stored.push(("icon", icon.clone()));
            }
            if let Some((version, core, build)) = &context.server_core {
                self.server = Some((version.clone(), core.clone()));
                stored.push(("core", core.clone()));
                if let Some(build) = build {
                    stored.push(("core_version", build.clone()));
                }
            }
            self.load(&stored);
        }
    }

    /// The build of the stored core means nothing for another one.
    fn follow_core(&mut self) {
        let (Some(core), Some(build)) = (self.position("core"), self.position("core_version"))
        else {
            return;
        };
        let same = self.unchanged(core);
        let Some(Value::Text(stored)) = self.stored.as_ref().map(|s| &s[build]) else {
            return;
        };
        let stored = stored.text().to_string();
        if let Value::Text(input) = &mut self.values[build] {
            if !same && input.text() == stored {
                input.clear();
            } else if same && input.is_empty() {
                *input = stored.into();
            }
        }
    }

    pub fn is_set(&self, at: usize) -> bool {
        match &self.values[at] {
            Value::Flag(on) => *on,
            Value::Choice(chosen) => chosen.is_some(),
            Value::Text(input) => !input.is_empty(),
            Value::Optional(on, _) => *on,
        }
    }

    pub fn flag(&self, id: &str) -> bool {
        self.position(id).is_some_and(|at| self.is_set(at))
    }

    pub fn paste(&mut self, text: &str) {
        match self.values.get_mut(self.at) {
            Some(Value::Text(input)) => input.insert(text),
            Some(Value::Optional(on, input)) => {
                *on = true;
                input.insert(text);
            }
            _ => {}
        }
        self.edited();
        self.revalidate();
    }

    /// Whether the key changed the form.
    pub fn key(&mut self, key: KeyEvent, page: usize) -> bool {
        let count = self.values.len();
        if count == 0 {
            return false;
        }
        let before = self.at;
        match key.code {
            KeyCode::Tab if self.pick(true) => {}
            KeyCode::BackTab if self.pick(false) => {}
            KeyCode::Down | KeyCode::Tab => self.at = (self.at + 1) % count,
            KeyCode::Up | KeyCode::BackTab => self.at = (self.at + count - 1) % count,
            KeyCode::PageDown => self.at = (self.at + page).min(count - 1),
            KeyCode::PageUp => self.at = self.at.saturating_sub(page),
            _ => {
                let field = &self.spec.fields[self.at];
                match (&mut self.values[self.at], &field.kind) {
                    (Value::Flag(on), _) => match key.code {
                        KeyCode::Char(' ') | KeyCode::Left | KeyCode::Right => *on = !*on,
                        KeyCode::Backspace | KeyCode::Delete => *on = false,
                        _ => return false,
                    },
                    (Value::Choice(chosen), Kind::Choice(values)) => match key.code {
                        KeyCode::Right | KeyCode::Char(' ') => {
                            *chosen = match *chosen {
                                None => Some(0),
                                Some(i) if i + 1 < values.len() => Some(i + 1),
                                Some(_) => None,
                            }
                        }
                        KeyCode::Left => {
                            *chosen = match *chosen {
                                None => Some(values.len() - 1),
                                Some(0) => None,
                                Some(i) => Some(i - 1),
                            }
                        }
                        KeyCode::Backspace | KeyCode::Delete => *chosen = None,
                        // To the next value that starts with it
                        KeyCode::Char(c) => {
                            let from = chosen.map_or(0, |i| i + 1);
                            let found = (0..values.len())
                                .map(|step| (from + step) % values.len())
                                .find(|&i| {
                                    let first = values[i].0.chars().next();
                                    first.is_some_and(|f| f.eq_ignore_ascii_case(&c))
                                });
                            match found {
                                Some(i) => *chosen = Some(i),
                                None => return false,
                            }
                        }
                        _ => return false,
                    },
                    (Value::Optional(on, input), _) => match key.code {
                        KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if input.is_empty() => {
                            *on = !*on
                        }
                        KeyCode::Backspace if input.is_empty() => *on = false,
                        _ if input.key(key) => *on = true,
                        _ => return false,
                    },
                    (Value::Text(input), _) => {
                        if !input.key(key) {
                            return false;
                        }
                    }
                    _ => return false,
                }
                self.edited();
                self.revalidate();
            }
        }
        if self.position("core") == Some(before) {
            self.follow_core();
        }
        if self.at != before {
            self.entered();
        }
        true
    }

    fn revalidate(&mut self) {
        self.error = None;
    }

    /// The values of the field, as typed.
    fn typed(&self, at: usize) -> Result<Vec<String>, String> {
        let field = &self.spec.fields[at];
        let expand = |text: &str| {
            if field.path && (text == "~" || text.starts_with("~/")) {
                musutils::fs::expand(text).to_string_lossy().into_owned()
            } else {
                text.to_string()
            }
        };
        Ok(match (&self.values[at], &field.kind) {
            (Value::Choice(Some(i)), Kind::Choice(values)) => vec![values[*i].0.clone()],
            (Value::Text(input), Kind::Many) => split_args(input.text())
                .map_err(|e| format!("{}: {e}", field.label))?
                .iter()
                .map(|v| expand(v))
                .collect(),
            (Value::Text(input) | Value::Optional(true, input), _) if !input.is_empty() => {
                // An empty value can only be written
                let text = if input.text() == "\"\"" {
                    ""
                } else {
                    input.text()
                };
                vec![expand(text)]
            }
            _ => Vec::new(),
        })
    }

    /// The command line of the form, checked by clap.
    pub fn build(&self) -> Result<Invocation, String> {
        let (plain, _) = self.words(false)?;
        check(&plain).map_err(|e| self.without_secrets(e))?;
        let (args, shown) = self.words(true)?;
        let mut invocation = Invocation {
            args,
            shown,
            terminal: self.needs_terminal(),
            ..Invocation::default()
        };
        for (at, field) in self.spec.fields.iter().enumerate() {
            if !field.secret || !self.is_set(at) {
                continue;
            }
            let value = self.typed(at)?.concat();
            match self.delivery(field) {
                Delivery::Variable(name) => invocation.env.push((name, value)),
                Delivery::Input(_) => invocation.stdin = Some(value),
                Delivery::Argument => {}
            }
        }
        if let Some((_, value)) = self.piped_property() {
            invocation.stdin = Some(value);
        }
        check(&invocation.args).map_err(|e| self.without_secrets(e))?;
        Ok(invocation)
    }

    fn without_secrets(&self, mut text: String) -> String {
        for (at, field) in self.spec.fields.iter().enumerate() {
            if let (true, Value::Text(input)) = (field.secret, &self.values[at])
                && !input.is_empty()
            {
                text = text.replace(input.text(), HIDDEN);
            }
        }
        for (_, value) in self.secret_properties() {
            if !value.is_empty() {
                text = text.replace(&value, HIDDEN);
            }
        }
        super::text::sanitize(&text)
    }

    /// How a secret reaches the command: arguments are visible to every process.
    fn delivery(&self, field: &Field) -> Delivery {
        let on_input = |id: String| {
            let flag = self.spec.fields.iter().find(|f| f.id == id)?;
            Some(Delivery::Input(flag.label.clone()))
        };
        if field.id == "cookie" {
            Delivery::Variable("ELY_COOKIE")
        } else if let Some(found) = on_input(format!("{}_stdin", field.id)) {
            found
        } else if field.long.is_none()
            && let Some(found) = on_input("stdin".into())
        {
            found
        } else {
            Delivery::Argument
        }
    }

    /// Whether a secret of the form ends up in the arguments.
    pub fn exposes(&self) -> bool {
        let piped = usize::from(self.piped_property().is_some());
        if self.secret_properties().len() > piped {
            return true;
        }
        self.spec.fields.iter().enumerate().any(|(at, field)| {
            field.secret && self.is_set(at) && matches!(self.delivery(field), Delivery::Argument)
        })
    }

    /// The arguments and how they are shown. `deliver` keeps the secrets out
    /// that have another way.
    fn words(&self, deliver: bool) -> Result<(Vec<OsString>, String), String> {
        let mut args: Vec<OsString> = Vec::new();
        let mut shown = vec!["rml".to_string()];
        let mut positional = Vec::new();
        let mut open = false;
        let mut skipped: Option<&String> = None;
        let levels = self.spec.path.len();
        for level in 0..=levels {
            if level > 0 {
                args.push(self.spec.path[level - 1].clone().into());
                shown.push(self.spec.path[level - 1].clone());
            }
            for (at, field) in self.spec.fields.iter().enumerate() {
                if field.level != level || self.unchanged(at) {
                    continue;
                }
                if let Some(word) = self.unset(at)? {
                    let unset = format!("--unset={word}");
                    shown.push(unset.clone());
                    args.push(unset.into());
                }
                if !self.is_set(at) {
                    if field.long.is_none() && field.short.is_none() {
                        skipped.get_or_insert(&field.label);
                    }
                    continue;
                }
                if deliver && field.secret {
                    match self.delivery(field) {
                        Delivery::Variable(_) => continue,
                        Delivery::Input(flag) => {
                            args.push(flag.clone().into());
                            shown.push(flag);
                            continue;
                        }
                        Delivery::Argument => {}
                    }
                }
                let mut push = |word: String, show: String| {
                    args.push(word.into());
                    shown.push(quoted(&show));
                };
                let (name, joint) = match (&field.long, field.short) {
                    (Some(long), _) => (format!("--{long}"), "="),
                    (None, Some(short)) => (format!("-{short}"), ""),
                    (None, None) => {
                        // It would be taken for the one left out
                        if let Some(missing) = skipped {
                            return Err(format!("{} needs {missing} first", field.label));
                        }
                        let values = self.typed(at)?;
                        positional.extend(values.into_iter().map(|v| (v, field.secret)));
                        continue;
                    }
                };
                match field.kind {
                    Kind::Flag => push(name.clone(), name),
                    Kind::Count => {
                        let times = self.typed(at)?.concat();
                        let times: u8 = times
                            .parse()
                            .map_err(|_| format!("{name}: not a number: {times}"))?;
                        for _ in 0..times {
                            push(name.clone(), name.clone());
                        }
                    }
                    Kind::Many if !field.append => {
                        push(name.clone(), name);
                        for value in self.typed(at)? {
                            push(value.clone(), value);
                        }
                        open = true;
                    }
                    _ => {
                        let values = self.typed(at)?;
                        if values.is_empty() {
                            push(name.clone(), name.clone());
                            open = true;
                        }
                        let mut piped = self
                            .piped_property()
                            .filter(|_| deliver && field.id == "set");
                        for value in values {
                            let pair = value.split_once('=');
                            if let Some((key, _)) = pair
                                && piped.as_ref().is_some_and(|p| p.0 == key)
                            {
                                piped = None;
                                let flag = format!("--set-stdin={key}");
                                push(flag.clone(), flag);
                                continue;
                            }
                            let show = match value.split_once('=') {
                                _ if field.secret => HIDDEN.to_string(),
                                // The value of a variable may be a secret
                                Some((variable, _))
                                    if field.id == "env"
                                        || field.id == "set" && secret_key(variable) =>
                                {
                                    format!("{variable}={HIDDEN}")
                                }
                                _ => value.clone(),
                            };
                            push(
                                format!("{name}{joint}{value}"),
                                format!("{name}{joint}{show}"),
                            );
                        }
                    }
                }
            }
        }
        // Without it the last option could take the first word as its value
        if positional.iter().any(|(v, _)| v.starts_with('-')) || (open && !positional.is_empty()) {
            args.push("--".into());
            shown.push("--".into());
        }
        for (value, secret) in positional {
            shown.push(if secret {
                HIDDEN.into()
            } else {
                quoted(&value)
            });
            args.push(value.into());
        }
        Ok((args, super::text::sanitize(&shown.join(" "))))
    }

    /// The command line as it stands, right or wrong.
    pub fn preview(&self) -> String {
        match self.words(true) {
            Ok((_, shown)) => shown,
            Err(_) => format!("rml {}", self.spec.title()),
        }
    }

    /// The commands that ask something or belong to a game.
    fn needs_terminal(&self) -> bool {
        let path: Vec<&str> = self.spec.path.iter().map(String::as_str).collect();
        match path[..] {
            ["run", ..] => !self.flag("just_command") && !self.flag("instance_output"),
            ["login", "ms", "logout"] => false,
            ["login", ..] => true,
            // They print their plan and ask about it
            ["instance", "upgrade" | "repair"] => !self.flag("yes") && !self.flag("check"),
            // It prints the plan and asks about it
            ["modrinth", "install" | "install-version"] => {
                self.value("instance").is_some() && !self.flag("yes")
            }
            // It asks and names the instances that use the version
            ["versions", "remove"] => !self.flag("yes"),
            ["ely", "session", "set" | "import"] => true,
            ["server", "create" | "console" | "install"] => true,
            _ => false,
        }
    }

    /// What to ask before running, for a command that loses something. A command
    /// that would ask by itself is then told not to.
    pub fn confirm(&mut self) -> Option<Vec<String>> {
        // `modrinth install` asks only about a server
        let yes = self.position("yes").filter(|_| {
            self.spec.path.first().is_none_or(|p| p != "modrinth")
                || self.value("server").is_some()
                || self.value("instance").is_some()
        });
        let asks = yes.filter(|&at| asks_itself(&self.spec.fields[at]));
        let last = self.spec.path.last().map(String::as_str).unwrap_or("");
        let preview = yes.is_some() && asks.is_none() && !self.flag("yes");
        let harmless = ["check", "dry_run"].iter().any(|id| self.flag(id));
        // The question comes in the terminal, below the plan
        let shows_plan = (matches!(last, "upgrade" | "repair")
            && self.spec.path.first().is_some_and(|p| p == "instance")
            || self.spec.path == ["versions", "remove"]
            || self.spec.path.first().is_some_and(|p| p == "modrinth")
                && self.value("instance").is_some())
            && !self.flag("yes");
        if preview || harmless || shows_plan {
            return None;
        }
        let losing = ["force", "overwrite", "yes"].iter().any(|id| self.flag(id))
            || asks.is_some()
            || matches!(
                last,
                "delete"
                    | "remove"
                    | "snapshot-delete"
                    | "restore"
                    | "rollback"
                    | "logout"
                    | "unset"
                    | "takeoff"
            )
            || self.spec.path == ["config", "set"]
            || self.changes_players()
            || self.moves_server();
        if !losing {
            return None;
        }
        if let Some(at) = asks {
            self.values[at] = Value::Flag(true);
        }
        let mut lines = vec![format!("{}.", self.spec.about.trim_end_matches('.'))];
        if self.flag("allow_downgrade") {
            lines.push("An older version may damage the world.".into());
        }
        lines.extend([String::new(), self.preview()]);
        Some(lines)
    }

    /// Another version, core or build of a server: its files are replaced.
    fn moves_server(&self) -> bool {
        let changed = |id| {
            self.position(id)
                .is_some_and(|at| self.is_set(at) && !self.unchanged(at))
        };
        self.spec.path == ["server", "edit"]
            && ["version_id", "core", "core_version", "update_core"]
                .into_iter()
                .any(changed)
    }

    /// A ban or operator rights.
    fn changes_players(&self) -> bool {
        self.spec.path == ["server", "players"]
            && matches!(
                self.value("action").as_deref(),
                Some("ban" | "ban-ip" | "op")
            )
    }

    /// The typed `--set` pairs whose value is a secret.
    fn secret_properties(&self) -> Vec<(String, String)> {
        #[cfg(feature = "server")]
        if let Some(at) = self.position("set") {
            let pairs = self.typed(at).unwrap_or_default();
            return pairs
                .iter()
                .filter_map(|pair| pair.split_once('='))
                .filter(|(key, _)| rmlib::extra::server::is_secret_property(key))
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect();
        }
        Vec::new()
    }

    /// The one of them that `server edit` can take from its input instead.
    fn piped_property(&self) -> Option<(String, String)> {
        let edits = self.spec.path == ["server", "edit"] && !self.flag("set_stdin");
        edits.then(|| self.secret_properties().into_iter().next())?
    }

    /// Forgets the secrets once they were used.
    pub fn forget_secrets(&mut self) {
        for (field, value) in self.spec.fields.iter().zip(&mut self.values) {
            if let (true, Value::Text(input)) = (field.secret, value) {
                input.clear();
            }
        }
    }
}

fn secret_key(_key: &str) -> bool {
    #[cfg(feature = "server")]
    return rmlib::extra::server::is_secret_property(_key);
    #[cfg(not(feature = "server"))]
    false
}

/// Where in a `--set` field the first secret value starts, in characters.
pub fn secret_from(text: &str) -> Option<usize> {
    let mut start = 0;
    for word in text.split_inclusive(' ') {
        if let Some((key, _)) = word.split_once('=')
            && secret_key(key.trim_start_matches(['\'', '"']))
        {
            return Some(text[..start + key.len() + 1].chars().count());
        }
        start += word.len();
    }
    None
}

enum Delivery {
    Argument,
    Variable(&'static str),
    /// On the standard input, announced with this flag.
    Input(String),
}

/// Whether `--yes` only answers a question. Elsewhere the command shows what it
/// would do without it, and that is left to choose.
fn asks_itself(yes: &Field) -> bool {
    let help = yes.help.to_lowercase();
    help.contains("ask") || help.contains("confirm")
}

impl Form {
    /// The single value of the argument, as text.
    pub fn value(&self, id: &str) -> Option<String> {
        self.typed(self.position(id)?).ok()?.into_iter().next()
    }
}
