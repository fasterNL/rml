//! `rml resman <mods|resourcepacks|shaders|plugins> upgrade`.

#[cfg(feature = "instances")]
use std::io::IsTerminal;

use clap::{Args, ValueEnum};
#[cfg(feature = "instances")]
use clap_complete::engine::ArgValueCompleter;
#[cfg(feature = "instances")]
use musutils::types::Status;
#[cfg(feature = "instances")]
use rmlib::extra::instances::{UpgradeEvent, UpgradeKind, UpgradeOptions};
use rmlib::extra::modrinth::VersionType;

#[cfg(feature = "instances")]
use crate::cli::commands::instance::snapshot::{confirm, report};
#[cfg(feature = "instances")]
use crate::cli::commands::plan::{lines, to_json};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Channel {
    Release,
    Beta,
    Alpha,
}

impl From<Channel> for VersionType {
    fn from(channel: Channel) -> Self {
        match channel {
            Channel::Release => Self::Release,
            Channel::Beta => Self::Beta,
            Channel::Alpha => Self::Alpha,
        }
    }
}

#[derive(Args, Debug, Clone)]
pub struct UpgradeFlags {
    #[arg(long, conflicts_with = "files", help = "Upgrade every file")]
    pub all: bool,

    #[arg(long, help = "Only print the plan")]
    pub check: bool,

    #[arg(short, long, help = "Do not ask for confirmation")]
    pub yes: bool,

    #[arg(
        long,
        value_enum,
        default_value = "release",
        help = "Least stable releases to take"
    )]
    pub channel: Channel,

    #[arg(
        long,
        help = "Proceed despite incompatibilities and unmet dependencies"
    )]
    pub allow_incompatible: bool,

    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

#[cfg(feature = "instances")]
#[derive(Args, Debug, Clone)]
pub struct UpgradeArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub instance: String,

    #[arg(
        value_name = "FILE",
        required_unless_present_any = ["all", "check"],
        help = "Names of the files to upgrade, without their folder"
    )]
    pub files: Vec<String>,

    #[command(flatten)]
    pub flags: UpgradeFlags,
}

#[cfg(all(feature = "server", feature = "resman-mods"))]
#[derive(Args, Debug, Clone)]
pub struct ModsUpgradeArgs {
    #[arg(
        required_unless_present = "server",
        help = "Name of the instance; with --server, a file to upgrade",
        add = ArgValueCompleter::new(crate::cli::completion::instance_names)
    )]
    pub instance: Option<String>,

    #[arg(
        value_name = "FILE",
        required_unless_present_any = ["all", "check", "server"],
        help = "Names of the files to upgrade, without their folder"
    )]
    pub files: Vec<String>,

    #[arg(
        long,
        value_name = "NAME",
        help = "Upgrade the mods of a server of yours instead of an instance",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub server: Option<String>,

    #[command(flatten)]
    pub flags: UpgradeFlags,
}

#[cfg(all(feature = "server", feature = "resman-plugins"))]
#[derive(Args, Debug, Clone)]
pub struct PluginsUpgradeArgs {
    #[arg(
        long,
        value_name = "NAME",
        required = true,
        help = "A server of yours",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub server: String,

    #[arg(
        value_name = "FILE",
        required_unless_present_any = ["all", "check"],
        help = "Names of the files to upgrade, without their folder"
    )]
    pub files: Vec<String>,

    #[command(flatten)]
    pub flags: UpgradeFlags,
}

#[cfg(all(feature = "server", feature = "resman-mods"))]
pub async fn mods(args: ModsUpgradeArgs) {
    let Some(server) = args.server else {
        let Some(instance) = args.instance else {
            crate::cli::fail("name an instance or pass --server")
        };
        let args = UpgradeArgs {
            instance,
            files: args.files,
            flags: args.flags,
        };
        return handle(args, UpgradeKind::Mods).await;
    };
    // With a server every word names a file
    let files: Vec<String> = args.instance.into_iter().chain(args.files).collect();
    if args.flags.all && !files.is_empty() {
        crate::cli::fail("--all cannot be used with file names");
    }
    if !args.flags.all && !args.flags.check && files.is_empty() {
        crate::cli::fail("name the files to upgrade, or pass --all or --check");
    }
    server_upgrade(&server, "mods", files, args.flags).await;
}

#[cfg(all(feature = "server", feature = "resman-plugins"))]
pub async fn plugins(args: PluginsUpgradeArgs) {
    server_upgrade(&args.server, "plugins", args.files, args.flags).await;
}

#[cfg(all(
    feature = "server",
    any(feature = "resman-mods", feature = "resman-plugins")
))]
async fn server_upgrade(name: &str, kind: &str, files: Vec<String>, flags: UpgradeFlags) {
    use crate::cli::commands::plan;
    super::server_content(name, kind).unwrap_or_else(|e| crate::cli::fail(e));
    let servers = plan::servers();
    if !flags.check {
        plan::recover(&servers, name);
    }
    let plan = servers
        .plan_content_upgrade(name, &files, flags.channel.into())
        .await
        .unwrap_or_else(|e| plan::server_fail(e));
    let answers = plan::Answers {
        check: flags.check,
        yes: flags.yes,
        allow_incompatible: flags.allow_incompatible,
        json: flags.json,
    };
    plan::apply_to_server(&servers, plan, answers).await;
}

#[cfg(feature = "instances")]
pub async fn handle(args: UpgradeArgs, kind: UpgradeKind) {
    let (instance, files, args) = (args.instance, args.files, args.flags);
    let instances = crate::cli::commands::instance::instances();
    let mut options = UpgradeOptions::default();
    options.kind = kind;
    options.files = files;
    options.channel = args.channel.into();
    if !args.check {
        instances
            .snapshots(&instance)
            .and_then(|s| s.recover(report))
            .unwrap_or_else(|e| crate::cli::fail(e));
    }
    let plan = instances
        .plan_upgrade(&instance, &options)
        .await
        .unwrap_or_else(|e| crate::cli::fail(e));

    let stops =
        args.check || plan.is_empty() || (!plan.problems.is_empty() && !args.allow_incompatible);
    if !args.json {
        println!("{}", lines(&plan).join("\n"));
    } else if stops {
        println!("{}", to_json(&plan, false, None));
    } else if !args.yes {
        // Standard output is for the JSON result; the question needs the plan
        eprintln!("{}", lines(&plan).join("\n"));
    }
    if args.check || plan.is_empty() {
        return;
    }
    if stops {
        crate::cli::fail("blocked by the problems above; --allow-incompatible overrides");
    }
    confirm("Apply these changes?", args.yes);

    let show_progress = std::io::stderr().is_terminal();
    let result = instances
        .apply_upgrade(&plan, args.allow_incompatible, |event| match event {
            UpgradeEvent::Downloading { file, done, total } if show_progress => {
                eprintln!(
                    "{}: downloading {}/{total}: {file}",
                    Status::Task.for_stderr(),
                    done + 1
                )
            }
            UpgradeEvent::Snapshot(event) => report(event),
            _ => {}
        })
        .await;
    match result {
        Ok(done) if args.json => println!("{}", to_json(&plan, true, done.snapshot)),
        Ok(done) => println!(
            "{}: upgraded {}, added {}{}",
            Status::Ok.as_colored_str(),
            done.upgraded,
            done.added,
            done.snapshot
                .map(|id| format!("; `rml instance rollback {} {id}` undoes it", plan.instance))
                .unwrap_or_default()
        ),
        Err(e) => crate::cli::fail(e),
    }
}
