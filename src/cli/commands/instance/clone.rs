use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;

#[derive(Args, Debug)]
pub struct CloneArgs {
    #[arg(value_name = "SRC", add = ArgValueCompleter::new(crate::cli::completion::instance_names))]
    pub source: String,

    #[arg(value_name = "DST", help = "Name of the copy")]
    pub name: String,
}

pub fn handle(args: CloneArgs) {
    match super::instances().clone_instance(&args.source, &args.name) {
        Ok(instance) => println!(
            "{}: copied '{}' to {}",
            Status::Ok.as_colored_str(),
            args.source,
            instance.dir.display()
        ),
        Err(e) => crate::cli::fail(e),
    }
}
