use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;

#[derive(Args, Debug)]
pub struct ShortcutArgs {
    #[arg(add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub name: String,

    #[arg(
        long,
        conflicts_with = "desktop",
        help = "Remove the entries of the instance"
    )]
    pub remove: bool,

    #[arg(long, help = "Also put the entry on the desktop")]
    pub desktop: bool,
}

pub fn handle(args: ShortcutArgs) {
    let instances = super::instances();
    let result = if args.remove {
        instances.remove_shortcut(&args.name)
    } else {
        let launcher = std::env::current_exe()
            .unwrap_or_else(|e| crate::cli::fail(format!("cannot find the rml program: {e}")));
        instances.create_shortcut(&args.name, &launcher, args.desktop)
    };
    let done = if args.remove { "removed" } else { "created" };
    match result {
        Ok(paths) if paths.is_empty() => {
            println!("{}: no shortcut to remove", Status::Inf.as_colored_str())
        }
        Ok(paths) => {
            for path in paths {
                println!("{}: {done} {}", Status::Ok.as_colored_str(), path.display());
            }
        }
        Err(e) => crate::cli::fail(e),
    }
}
