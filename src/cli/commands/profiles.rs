use crate::cli::fail;
use clap::{Args, Subcommand, ValueEnum};
use rmlib::extra::profiles::{self, ProfileKind};
use serde_json::json;
use std::path::PathBuf;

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
    List,
    /// Show account metadata without credentials
    Show { name: String },
    /// Delete a saved profile
    Delete { name: String },
}
pub fn handle(args: ProfileArgs) {
    let kind = match args.provider {
        Provider::Ms => ProfileKind::Ms,
        Provider::Ely => ProfileKind::Ely,
    };
    let dir = args.auth_path.map(musutils::fs::expand);
    let dir = dir.as_deref();
    let value = match args.action {
        Action::List => {
            let names = profiles::list_profiles_at(dir, kind).unwrap_or_else(|e| fail(e));
            if !args.json {
                for name in names {
                    println!("{name}")
                }
                return;
            }
            json!(names)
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
