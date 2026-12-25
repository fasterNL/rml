use clap::{Args, ValueEnum};
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::{PlayerAction, PlayerDone, PlayerList};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Action {
    /// Put a player off the server
    Kick,
    /// Ban a player
    Ban,
    /// Lift the ban of a player
    Pardon,
    /// Ban an address, or that of a player who is online
    BanIp,
    /// Lift the ban of an address
    PardonIp,
    /// Make a player an operator
    Op,
    /// Take the operator rights away
    Deop,
    /// Add a player to the whitelist
    WhitelistAdd,
    /// Remove a player from the whitelist
    WhitelistRemove,
    /// Let in only players on the whitelist
    WhitelistOn,
    /// Let in anyone
    WhitelistOff,
}

impl From<Action> for PlayerAction {
    fn from(action: Action) -> Self {
        match action {
            Action::Kick => Self::Kick,
            Action::Ban => Self::Ban,
            Action::Pardon => Self::Pardon,
            Action::BanIp => Self::BanIp,
            Action::PardonIp => Self::PardonIp,
            Action::Op => Self::Op,
            Action::Deop => Self::Deop,
            Action::WhitelistAdd => Self::WhitelistAdd,
            Action::WhitelistRemove => Self::WhitelistRemove,
            Action::WhitelistOn => Self::WhitelistOn,
            Action::WhitelistOff => Self::WhitelistOff,
        }
    }
}

#[derive(Args, Debug)]
pub struct PlayersArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(
        value_enum,
        help = "What to do (default: list who is online and on the lists). A stopped server only loses entries"
    )]
    pub action: Option<Action>,

    #[arg(
        help = "Player name; an address for pardon-ip, either for ban-ip",
        requires = "action",
        add = ArgValueCompleter::new(crate::cli::completion::server_players)
    )]
    pub player: Option<String>,

    #[arg(
        long,
        value_name = "TEXT",
        requires = "action",
        help = "Reason of a kick or a ban"
    )]
    pub reason: Option<String>,

    #[arg(
        short,
        long,
        conflicts_with = "action",
        help = "Print machine-readable JSON output"
    )]
    pub json: bool,
}

pub fn handle(args: PlayersArgs) {
    let servers = super::servers();
    let Some(action) = args.action else {
        return list(&args.name, args.json);
    };
    let done = servers
        .player_action(
            &args.name,
            action.into(),
            args.player.as_deref(),
            args.reason.as_deref(),
        )
        .unwrap_or_else(|e| super::fail(e));
    match done {
        PlayerDone::Sent(cursor) => {
            let client = servers
                .connect(&args.name)
                .unwrap_or_else(|e| super::fail(e));
            super::console::follow_answer(&client, cursor, &|line| line.starts_with("> "));
        }
        PlayerDone::Removed => println!(
            "{}: removed {}",
            Status::Ok.as_colored_str(),
            super::shown(&args.player.unwrap_or_default())
        ),
    }
}

fn list(name: &str, json: bool) {
    let servers = super::servers();
    let server = servers.get(name).unwrap_or_else(|e| super::fail(e));
    let status = servers.status(name).unwrap_or_else(|e| super::fail(e));
    let lists = PlayerList::ALL.map(|list| {
        let entries = server.players(list).unwrap_or_else(|e| super::fail(e));
        (list, entries)
    });
    if json {
        let mut out = serde_json::json!({"online": status.players});
        for (list, entries) in lists {
            let entries: Vec<_> = entries
                .iter()
                .map(|e| serde_json::json!({"name": e.name, "note": e.note}))
                .collect();
            out[list.as_str()] = entries.into();
        }
        println!("{out}");
        return;
    }
    for player in &status.players {
        println!("online\t{}", super::shown(player));
    }
    let mut none = status.players.is_empty();
    for (list, entries) in lists {
        for entry in entries {
            none = false;
            let note = if entry.note.is_empty() {
                String::new()
            } else {
                format!("\t{}", super::shown(&entry.note))
            };
            println!("{}\t{}{note}", list.as_str(), super::shown(&entry.name));
        }
    }
    if none {
        eprintln!("nobody is online or listed");
    }
}
