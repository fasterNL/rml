//! `rml instance check-upgrades`: what every instance could be upgraded to.

use clap::{Args, ValueEnum};
use rmlib::extra::instances::{UpgradeError, UpgradeKind, UpgradeOptions};
use serde_json::json;

use crate::cli::commands::modrinth::ReleaseType;
use crate::cli::commands::plan::{lines, to_json};
use crate::cli::text::sanitize;

/// How many instances are asked about at once.
const AT_ONCE: usize = 4;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Kind {
    Mods,
    Resourcepacks,
    Shaders,
}

#[derive(Args, Debug)]
pub struct CheckUpgradesArgs {
    #[arg(
        long,
        value_enum,
        default_value = "mods",
        help = "Which files to check"
    )]
    pub kind: Kind,

    #[arg(
        long,
        value_enum,
        default_value = "release",
        help = "Least stable releases to take"
    )]
    pub channel: ReleaseType,

    #[cfg(feature = "curseforge")]
    #[command(flatten)]
    pub downloads: crate::cli::commands::curseforge::DownloadsFlag,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

pub async fn handle(args: CheckUpgradesArgs) {
    let mut options = UpgradeOptions::default();
    options.kind = match args.kind {
        Kind::Mods => UpgradeKind::Mods,
        Kind::Resourcepacks => UpgradeKind::ResourcePacks,
        Kind::Shaders => UpgradeKind::Shaders,
    };
    options.channel = args.channel.into();
    #[cfg(feature = "curseforge")]
    {
        options.curseforge = crate::cli::commands::curseforge::key::optional();
        options.downloads = args.downloads.dir();
    }
    let instances = super::instances();
    let plans = instances
        .plan_upgrades(&options, AT_ONCE)
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));
    // Without a loader there is nothing to upgrade, which is no failure
    let failed = plans.iter().any(|(_, plan)| match plan {
        Err(
            UpgradeError::NoLoader(_) | UpgradeError::NoVersion(_) | UpgradeError::Unsupported(_),
        ) => false,
        plan => plan.is_err(),
    });
    if args.json {
        let all: Vec<_> = plans
            .iter()
            .map(|(name, plan)| match plan {
                Ok(plan) => to_json(plan, false, None),
                Err(e) => json!({"instance": name, "error": e.to_string()}),
            })
            .collect();
        println!("{}", serde_json::Value::from(all));
        if failed {
            std::process::exit(1);
        }
        return;
    }
    if plans.is_empty() {
        eprintln!("no instances in {}", instances.root().display());
    }
    for (name, plan) in plans {
        let name = sanitize(&name);
        match plan {
            Ok(plan) => {
                let lines = lines(&plan);
                println!("{name}: {}", sanitize(&lines[0]));
                for line in &lines[1..] {
                    println!("{}", sanitize(line));
                }
            }
            Err(e) => println!("{name}: error: {}", sanitize(&e.to_string())),
        }
    }
    if failed {
        std::process::exit(1);
    }
}
