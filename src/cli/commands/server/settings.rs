use std::path::PathBuf;

use clap::{Args, ValueEnum};
use clap_complete::engine::ArgValueCompleter;
use rmlib::extra::server::{Address, Properties, ServerConfig};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum GameMode {
    Survival,
    Creative,
    Adventure,
    Spectator,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Difficulty {
    Peaceful,
    Easy,
    Normal,
    Hard,
}

/// What `create` and `edit` have in common.
/// The icon is not part of the configs: the commands take it out first.
#[derive(Args, Debug, Clone)]
pub struct SettingsArgs {
    #[arg(
        long,
        value_name = "ADDRESS",
        value_parser = clap::builder::ValueParser::new(|text: &str| text.parse::<Address>()),
        help = "Who can connect: localhost (only this computer), 0.0.0.0 (every network), or one IP address or host name of this computer",
        add = ArgValueCompleter::new(crate::cli::completion::server_listen_addresses)
    )]
    pub address: Option<Address>,

    #[arg(
        long,
        value_name = "PORT",
        value_parser = clap::value_parser!(u16).range(1..),
        help = "Port of the server (a new one has 25565)"
    )]
    pub port: Option<u16>,

    #[arg(short, long, help = "Memory for the server: 4G, 512M, or a number of gigabytes",
        add = ArgValueCompleter::new(crate::cli::completion::memory_sizes)
    )]
    pub ram: Option<String>,

    #[arg(
        long,
        value_name = "RUNTIME_OR_PATH",
        help = "Java runtime name, executable path, or command on PATH (default: the one the version needs, installed if absent)",
        add = ArgValueCompleter::new(crate::cli::completion::java_runtimes)
    )]
    pub java: Option<PathBuf>,

    #[arg(long, allow_hyphen_values = true, help = "Additional JVM arguments",
        add = ArgValueCompleter::new(crate::cli::completion::jvm_args)
    )]
    pub jvm_args: Option<String>,

    #[arg(
        long,
        value_name = "BOOL",
        num_args = 0..=1,
        default_missing_value = "true",
        help = "Start again after a crash, at most 3 times in 10 minutes"
    )]
    pub auto_restart: Option<bool>,

    #[arg(
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u32).range(1..),
        help = "Back up a changed world before each start and keep this many such backups (off by default)"
    )]
    pub backup_before_start: Option<u32>,

    #[arg(
        long,
        value_name = "BOOL",
        help = "Whether players need a Minecraft account (a new server: true)"
    )]
    pub online_mode: Option<bool>,

    #[arg(
        long,
        value_name = "BOOL",
        help = "Whether only players on the whitelist can join"
    )]
    pub white_list: Option<bool>,

    #[arg(long, value_name = "NUMBER", help = "How many players can be online")]
    pub max_players: Option<u32>,

    #[arg(long, value_enum, help = "Game mode of new players")]
    pub gamemode: Option<GameMode>,

    #[arg(long, value_enum, help = "Difficulty")]
    pub difficulty: Option<Difficulty>,

    #[arg(
        long,
        value_name = "TEXT",
        help = "Text under the name in the server list"
    )]
    pub motd: Option<String>,

    #[arg(
        long,
        value_name = "NAME",
        help = "Icon of the server: a PNG of the icons directory, named without .png",
        add = ArgValueCompleter::new(crate::cli::completion::icons)
    )]
    pub icon: Option<String>,

    #[arg(
        long,
        value_name = "KEY=VALUE",
        value_parser = parse_property,
        help = "Set any property of server.properties; may be repeated",
        add = ArgValueCompleter::new(crate::cli::completion::server_property_values)
    )]
    pub set: Vec<(String, String)>,
}

fn parse_property(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((key, value)) if !key.trim().is_empty() => {
            Ok((key.trim().to_string(), value.to_string()))
        }
        _ => Err("expected KEY=VALUE".into()),
    }
}

/// Before 1.14 modes and difficulties are numbers.
fn wants_numbers(version: &str) -> bool {
    // Alpha and beta are older still
    version.starts_with("a1.")
        || version.starts_with("b1.")
        || version
            .strip_prefix("1.")
            .and_then(|rest| rest.split(['.', '-']).next()?.parse::<u32>().ok())
            .is_some_and(|minor| minor < 14)
}

fn word<T: ValueEnum>(value: T, number: usize, version: &str) -> String {
    match value.to_possible_value() {
        Some(name) if !wants_numbers(version) => name.get_name().to_string(),
        _ => number.to_string(),
    }
}

impl SettingsArgs {
    /// Whether [`Self::store`] writes to `server.properties`.
    pub fn touches_properties(&self) -> bool {
        self.address.is_some()
            || self.port.is_some()
            || self.online_mode.is_some()
            || self.white_list.is_some()
            || self.max_players.is_some()
            || self.gamemode.is_some()
            || self.difficulty.is_some()
            || self.motd.is_some()
            || !self.set.is_empty()
    }

    /// Changes what was given and leaves the rest.
    pub fn store(self, config: &mut ServerConfig, properties: &mut Properties) {
        if self.ram.is_some() {
            config.ram = self.ram;
        }
        if let Some(java) = self.java {
            config.java = Some(super::java_setting(java));
        }
        if self.jvm_args.is_some() {
            config.jvm_args = self.jvm_args.filter(|args| !args.trim().is_empty());
        }
        if self.backup_before_start.is_some() {
            config.backup_before_start = self.backup_before_start;
        }
        if let Some(on) = self.auto_restart {
            config.auto_restart = on;
        }
        if let Some(address) = &self.address {
            properties.set_address(address);
        }
        let version = &config.version_id;
        for (key, value) in [
            ("server-port", self.port.map(|v| v.to_string())),
            ("online-mode", self.online_mode.map(|v| v.to_string())),
            ("white-list", self.white_list.map(|v| v.to_string())),
            ("max-players", self.max_players.map(|v| v.to_string())),
            (
                "gamemode",
                self.gamemode.map(|v| word(v, v as usize, version)),
            ),
            (
                "difficulty",
                self.difficulty.map(|v| word(v, v as usize, version)),
            ),
            ("motd", self.motd),
        ] {
            if let Some(value) = value {
                properties.set(key, &value);
            }
        }
        for (key, value) in &self.set {
            properties.set(key, value);
        }
    }
}
