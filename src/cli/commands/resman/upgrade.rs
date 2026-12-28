//! `rml resman <mods|resourcepacks|shaders|plugins> upgrade`.

use clap::{Args, ValueEnum};
#[cfg(feature = "instances")]
use clap_complete::engine::ArgValueCompleter;
#[cfg(all(
    feature = "instances",
    any(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders"
    )
))]
use rmlib::extra::instances::{UpgradeKind, UpgradeOptions};
use rmlib::extra::modrinth::VersionType;

#[cfg(all(
    feature = "instances",
    any(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders"
    )
))]
use crate::cli::commands::instance::snapshot::report;
#[cfg(all(
    feature = "instances",
    any(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders"
    )
))]
use crate::cli::commands::plan::{Answers, apply_to_instance};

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

    #[cfg(feature = "curseforge")]
    #[command(flatten)]
    pub downloads: crate::cli::commands::curseforge::DownloadsFlag,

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

    #[cfg(feature = "curseforge")]
    #[command(flatten)]
    pub downloads: crate::cli::commands::curseforge::DownloadsFlag,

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
            #[cfg(feature = "curseforge")]
            downloads: args.downloads,
            flags: args.flags,
        };
        return handle(args, UpgradeKind::Mods).await;
    };
    #[cfg(feature = "curseforge")]
    if args.downloads.downloads.is_some() {
        crate::cli::fail("--downloads cannot be used with --server");
    }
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
    plan::need_loader(&servers, name);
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

#[cfg(all(
    feature = "instances",
    any(
        feature = "resman-mods",
        feature = "resman-resourcepacks",
        feature = "resman-shaders"
    )
))]
pub async fn handle(args: UpgradeArgs, kind: UpgradeKind) {
    #[cfg(feature = "curseforge")]
    let downloads = args.downloads.dir();
    let (instance, files, args) = (args.instance, args.files, args.flags);
    let instances = crate::cli::commands::instance::instances();
    let mut options = UpgradeOptions::default();
    options.kind = kind;
    options.files = files;
    options.channel = args.channel.into();
    #[cfg(feature = "curseforge")]
    {
        options.curseforge = crate::cli::commands::curseforge::key::optional();
        options.downloads = downloads;
    }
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

    let answers = Answers {
        check: args.check,
        yes: args.yes,
        allow_incompatible: args.allow_incompatible,
        json: args.json,
    };
    apply_to_instance(&instances, plan, answers).await;
}
