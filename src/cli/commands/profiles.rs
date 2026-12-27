use crate::cli::fail;
use clap::{Args, Subcommand, ValueEnum};
use clap_complete::engine::ArgValueCompleter;
use rmlib::core::secret::is_encrypted;
use rmlib::extra::profiles::{self, DefaultAccount, ProfileKind};
use serde_json::json;
use std::path::{Path, PathBuf};

#[derive(ValueEnum, Clone, Copy)]
pub enum Provider {
    Ms,
    Ely,
}
#[derive(Args)]
pub struct ProfileArgs {
    #[arg(
        long,
        value_enum,
        default_value = "ms",
        global = true,
        help = "Account provider for profile commands"
    )]
    provider: Provider,
    #[arg(long, global = true, help = "Directory that contains saved profiles")]
    auth_path: Option<PathBuf>,
    #[arg(short = 'j', long, global = true, help = "Print results as JSON")]
    json: bool,
    #[command(subcommand)]
    action: Action,
}
#[derive(Subcommand)]
enum Action {
    /// List saved names for the selected provider
    List {
        #[arg(long, help = "List the stored offline names instead")]
        offline: bool,
    },
    /// Show account metadata without credentials
    Show { name: String },
    /// Delete a saved profile
    Delete { name: String },
    /// Show the account of launches that name none
    Default,
    /// Choose the account of launches that name none
    SetDefault {
        #[arg(
            help = "Saved profile of the provider, or a player name with --offline",
            add = ArgValueCompleter::new(crate::cli::completion::profile_names)
        )]
        name: String,
        #[arg(long, help = "Play offline under this name; it is stored too")]
        offline: bool,
    },
    /// Have no default account
    ClearDefault,
    /// Store an offline player name
    AddOffline {
        #[arg(help = "Player name")]
        name: String,
    },
    /// Forget a stored offline player name
    RemoveOffline {
        #[arg(help = "Stored offline name")]
        name: String,
    },
}

fn described(account: &DefaultAccount) -> serde_json::Value {
    match account {
        DefaultAccount::Offline { username } => {
            json!({"provider":"offline","username":username})
        }
        DefaultAccount::Profile { kind, username } => {
            json!({"provider":kind,"username":username})
        }
    }
}

fn encrypted(dir: Option<&Path>, kind: ProfileKind, name: &str) -> bool {
    let check = || {
        let path = profiles::profile_path_at(dir, kind, name);
        path.is_ok_and(|path| is_encrypted(&path).unwrap_or(true))
    };
    // Reading encrypts the file of an older version
    check() || (profiles::load_profile_at(dir, kind, name).is_ok() && check())
}

pub fn handle(args: ProfileArgs) {
    let kind = match args.provider {
        Provider::Ms => ProfileKind::Ms,
        Provider::Ely => ProfileKind::Ely,
    };
    let dir = args.auth_path.map(musutils::fs::expand);
    let dir = dir.as_deref();
    let value = match args.action {
        Action::List { offline: true } => {
            let names = profiles::offline_players_at(dir).unwrap_or_else(|e| fail(e));
            if !args.json {
                for name in names {
                    println!("{name}")
                }
                return;
            }
            json!(names)
        }
        Action::List { offline: false } => {
            let names = profiles::list_profiles_at(dir, kind).unwrap_or_else(|e| fail(e));
            let encrypted = |name: &String| encrypted(dir, kind, name);
            if !args.json {
                for name in names {
                    let mark = if encrypted(&name) {
                        ""
                    } else {
                        "\tnot encrypted"
                    };
                    println!("{}{mark}", crate::cli::text::sanitize(&name))
                }
                return;
            }
            let row = |name: &String| json!({"username":name,"encrypted":encrypted(name)});
            json!(names.iter().map(row).collect::<Vec<_>>())
        }
        Action::Show { name } => {
            let p = profiles::load_profile_at(dir, kind, &name)
                .unwrap_or_else(|e| fail(e))
                .unwrap_or_else(|| fail("profile not found"));
            json!({"provider":kind,"username":p.username,"uuid":p.uuid,"has_license":p.has_license})
        }
        Action::Delete { name } => {
            if !profiles::profile_path_at(dir, kind, &name)
                .unwrap_or_else(|e| fail(e))
                .is_file()
            {
                fail("profile not found")
            }
            profiles::delete_profile_at(dir, kind, &name).unwrap_or_else(|e| fail(e));
            json!({"deleted":name})
        }
        Action::Default => {
            let default = profiles::default_account_at(dir).unwrap_or_else(|e| fail(e));
            let default = default.as_ref().map(described);
            if !args.json {
                if default.is_none() {
                    println!("no default account");
                    return;
                }
                default.unwrap_or_default()
            } else {
                json!({"default":default})
            }
        }
        Action::SetDefault { name, offline } => {
            let account = if offline {
                profiles::add_offline_player_at(dir, &name).unwrap_or_else(|e| fail(e));
                DefaultAccount::Offline { username: name }
            } else {
                DefaultAccount::Profile {
                    kind,
                    username: name,
                }
            };
            profiles::set_default_account_at(dir, &account).unwrap_or_else(|e| fail(e));
            described(&account)
        }
        Action::ClearDefault => {
            profiles::clear_default_account_at(dir).unwrap_or_else(|e| fail(e));
            json!({"default":null})
        }
        Action::AddOffline { name } => {
            profiles::add_offline_player_at(dir, &name).unwrap_or_else(|e| fail(e));
            json!({"added":name})
        }
        Action::RemoveOffline { name } => {
            // A default that was never stored is cleared all the same
            let was_default = profiles::default_account_at(dir).unwrap_or_else(|e| fail(e))
                == Some(DefaultAccount::Offline {
                    username: name.clone(),
                });
            if !profiles::remove_offline_player_at(dir, &name).unwrap_or_else(|e| fail(e))
                && !was_default
            {
                fail("offline name not found")
            }
            json!({"removed":name})
        }
    };
    if args.json {
        println!("{value}")
    } else if let Some(obj) = value.as_object() {
        for (k, v) in obj {
            println!(
                "{k}: {}",
                v.as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| v.to_string())
            );
        }
    }
}
