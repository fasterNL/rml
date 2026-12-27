use clap::{Args, ValueEnum};
use clap_complete::engine::{ArgValueCompleter, CompletionCandidate};

use crate::cli::fail;
use crate::shared::discord::{BUTTONS, Change, Field, PICTURES, State, VARIABLES};

#[derive(Args, Debug)]
pub struct EditArgs {
    #[arg(value_enum, help = "Which state")]
    pub state: State,

    #[arg(
        long,
        value_name = "TEXT",
        allow_hyphen_values = true,
        help = "First line, with values such as {instance}, or none"
    )]
    pub line1: Option<String>,

    #[arg(
        long,
        value_name = "TEXT",
        allow_hyphen_values = true,
        help = "Second line, or none"
    )]
    pub line2: Option<String>,

    #[arg(
        long,
        value_name = "PICTURE",
        help = pictures("Large picture"),
        add = ArgValueCompleter::new(complete_picture)
    )]
    pub large: Option<String>,

    #[arg(
        long,
        value_name = "PICTURE",
        help = "Small picture, as --large",
        add = ArgValueCompleter::new(complete_picture)
    )]
    pub small: Option<String>,

    #[arg(long, value_name = "BOOL", help = "Whether to show the time")]
    pub time: Option<bool>,

    #[arg(
        long,
        num_args = 1..=2,
        value_names = ["TEXT", "BUTTON"],
        help = buttons("First button: its text and what it opens, or only the latter"),
        add = ArgValueCompleter::new(complete_button)
    )]
    pub button1: Vec<String>,

    #[arg(
        long,
        num_args = 1..=2,
        value_names = ["TEXT", "BUTTON"],
        help = "Second button, as --button1",
        add = ArgValueCompleter::new(complete_button)
    )]
    pub button2: Vec<String>,

    #[arg(
        long,
        value_name = "FIELD",
        value_delimiter = ',',
        help = "Put the defaults back"
    )]
    pub unset: Vec<Unset>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Unset {
    Line1,
    Line2,
    Large,
    Small,
    Time,
    Button1,
    Button2,
    All,
}

fn listed(names: &[(&str, &str)]) -> String {
    let names: Vec<&str> = names.iter().map(|(name, _)| *name).collect();
    names.join(", ")
}

fn pictures(what: &str) -> String {
    format!("{what}: {}, or a link", listed(&PICTURES))
}

fn buttons(what: &str) -> String {
    format!("{what}: {}, or a link", listed(&BUTTONS))
}

fn complete(
    names: &[(&'static str, &'static str)],
    typed: &std::ffi::OsStr,
) -> Vec<CompletionCandidate> {
    let typed = typed.to_string_lossy();
    let names = names.iter().filter(|(name, _)| name.starts_with(&*typed));
    names
        .map(|(name, about)| CompletionCandidate::new(*name).help(Some((*about).into())))
        .collect()
}

fn complete_picture(typed: &std::ffi::OsStr) -> Vec<CompletionCandidate> {
    complete(&PICTURES, typed)
}

fn complete_button(typed: &std::ffi::OsStr) -> Vec<CompletionCandidate> {
    complete(&BUTTONS, typed)
}

impl EditArgs {
    fn changes(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        for unset in &self.unset {
            let field = match unset {
                Unset::Line1 => Field::Line1,
                Unset::Line2 => Field::Line2,
                Unset::Large => Field::Large,
                Unset::Small => Field::Small,
                Unset::Time => Field::Time,
                Unset::Button1 => Field::Button1,
                Unset::Button2 => Field::Button2,
                Unset::All => {
                    changes.extend(Field::ALL.map(|field| Change::Field(self.state, field, None)));
                    continue;
                }
            };
            changes.push(Change::Field(self.state, field, None));
        }
        let time = self.time.map(|time| time.to_string());
        let given: [(Field, Vec<&str>); 7] = [
            (Field::Line1, self.line1.as_deref().into_iter().collect()),
            (Field::Line2, self.line2.as_deref().into_iter().collect()),
            (Field::Large, self.large.as_deref().into_iter().collect()),
            (Field::Small, self.small.as_deref().into_iter().collect()),
            (Field::Time, time.as_deref().into_iter().collect()),
            (
                Field::Button1,
                self.button1.iter().map(String::as_str).collect(),
            ),
            (
                Field::Button2,
                self.button2.iter().map(String::as_str).collect(),
            ),
        ];
        for (field, words) in given.into_iter().filter(|(_, words)| !words.is_empty()) {
            let change = Change::field(self.state, field, &words);
            changes.push(change.unwrap_or_else(|e| fail(e)));
        }
        changes
    }
}

pub fn handle(args: EditArgs) {
    let changes = args.changes();
    if changes.is_empty() {
        let known = VARIABLES
            .iter()
            .filter(|known| known.2.contains(&args.state));
        let known: Vec<String> = known.map(|known| format!("{{{}}}", known.0)).collect();
        fail(format!(
            "nothing to change: give an option such as --line1; {} has {}",
            args.state,
            known.join(", ")
        ));
    }
    super::store(&changes);
    super::ok(format!("updated {}", args.state));
}
