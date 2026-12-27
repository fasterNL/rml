//! `rml server builds`: what `--core-version` can be.

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use rmlib::extra::server::{CoreBuild, ServerCore, core_builds, default_build};

#[derive(Args, Debug)]
pub struct BuildsArgs {
    #[arg(long, value_enum, value_name = "CORE", help = "The core")]
    pub core: super::Core,

    #[arg(
        long = "version",
        value_name = "VERSION",
        help = "Minecraft version ID",
        add = ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub version_id: String,

    #[arg(short = 'j', long, help = "Print machine-readable JSON")]
    pub json: bool,
}

pub async fn handle(args: BuildsArgs) {
    let core: ServerCore = args.core.into();
    let builds = core_builds(core, &args.version_id)
        .await
        .unwrap_or_else(|e| super::fail(e));
    let chosen = default_build(&builds);
    let is_default = |build: &CoreBuild| chosen == Some(build);
    if args.json {
        let list: Vec<_> = builds
            .iter()
            .map(|b| serde_json::json!({"id": b.id, "stable": b.stable, "default": is_default(b)}))
            .collect();
        println!("{}", serde_json::Value::from(list));
    } else if core == ServerCore::Vanilla {
        println!("Vanilla has no builds");
    } else if core == ServerCore::Custom {
        println!("A jar of your own has no builds");
    } else if builds.is_empty() {
        println!(
            "no {} builds for Minecraft {}",
            core.title(),
            super::shown(&args.version_id)
        );
    } else {
        for build in &builds {
            let mut line = super::shown(&build.id);
            if !build.stable {
                line.push_str("  not stable");
            }
            if is_default(build) {
                line.push_str("  (default)");
            }
            println!("{line}");
        }
    }
}
