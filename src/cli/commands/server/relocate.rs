//! `rml server rename` and `rml server clone`.

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;

#[derive(Args, Debug)]
pub struct RelocateArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(help = "The new name")]
    pub new_name: String,
}

pub fn rename(args: RelocateArgs) {
    let server = super::servers()
        .rename(&args.name, &args.new_name)
        .unwrap_or_else(|e| super::fail(e));
    println!(
        "{}: renamed '{}' to '{}'",
        Status::Ok.as_colored_str(),
        args.name,
        server.name
    );
}

pub fn copy(args: RelocateArgs) {
    let server = super::servers()
        .clone_server(&args.name, &args.new_name)
        .unwrap_or_else(|e| super::fail(e));
    let port = server.properties().and_then(|p| p.port());
    let port = port.unwrap_or_else(|e| super::fail(e));
    println!(
        "{}: copied '{}' as '{}', which has port {port}; start it with `rml server start {}`",
        Status::Ok.as_colored_str(),
        args.name,
        server.name,
        super::word(&server.name)
    );
}
