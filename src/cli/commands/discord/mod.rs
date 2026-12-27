mod edit;
mod show;

use clap::Subcommand;
use musutils::types::Status;

use crate::cli::fail;
use crate::shared::discord::{self, Change, Key, Settings, State};

#[derive(Subcommand)]
pub enum DiscordCommand {
    /// Show the activity in your Discord profile
    Enable {
        #[arg(
            value_enum,
            help = "Only this state (default: as they were; again for all)"
        )]
        state: Option<State>,
    },
    /// Show nothing, or another state instead of one
    Disable {
        #[arg(value_enum, help = "Only this state (default: the activity)")]
        state: Option<State>,
    },
    /// Print the settings and why nothing is shown
    Show {
        #[arg(short, long, help = "Print JSON")]
        json: bool,
    },
    /// Draw the card with example values; Discord gets nothing
    Preview {
        #[arg(value_enum, help = "Only this state (default: all)")]
        state: Option<State>,
    },
    /// Change how a state looks
    Edit(Box<edit::EditArgs>),
    /// Change what is common to all states
    Set {
        #[arg(value_enum, help = "What to change")]
        key: Key,
        #[arg(help = "true or false, or the minutes for idle")]
        value: String,
    },
    /// Put a default back
    Unset {
        #[arg(value_enum, help = "What to put back")]
        key: Key,
    },
}

pub fn handle(command: DiscordCommand) {
    match command {
        DiscordCommand::Enable { state } => switch(state, true),
        DiscordCommand::Disable { state } => switch(state, false),
        DiscordCommand::Show { json: false } => show::settings(),
        DiscordCommand::Show { json: true } => show::json(),
        DiscordCommand::Preview { state } => show::preview(state),
        DiscordCommand::Edit(args) => edit::handle(*args),
        DiscordCommand::Set { key, value } => {
            store(&[Change::key(key, &value).unwrap_or_else(|e| fail(e))]);
            ok(format!("{} = {}", key.name(), value.trim()));
        }
        DiscordCommand::Unset { key } => {
            store(&[Change::Key(key, None)]);
            ok(format!("{} is the default again", key.name()));
        }
    }
}

fn store(changes: &[Change]) {
    discord::change(changes).unwrap_or_else(|e| fail(e));
}

fn ok(text: String) {
    println!("{}: {text}", Status::Ok.as_colored_str());
}

fn switch(state: Option<State>, on: bool) {
    store(&[Change::Switch(state, on)]);
    let settings = Settings::read();
    if !settings.enabled {
        return ok("the Discord activity is off".into());
    }
    if let Some(state) = state.filter(|_| !on) {
        return ok(match settings.shown_as(state) {
            Some(shown) => format!("{state} is off, {shown} is shown instead"),
            None => format!("{state} is off, nothing is shown instead"),
        });
    }
    let shown = State::ALL
        .into_iter()
        .filter(|state| settings.is_on(*state));
    let shown: Vec<&str> = shown.map(State::name).collect();
    ok(format!(
        "the Discord activity is on in {}",
        shown.join(", ")
    ));
    show::warn_obstacles(&settings);
}
