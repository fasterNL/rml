use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::{STOP_TIMEOUT, Servers};

#[derive(Args, Debug)]
pub struct StopArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(
        long,
        help = "End it without waiting for it to save: what is not saved is lost"
    )]
    pub force: bool,
}

pub fn handle(args: StopArgs) {
    stop(&super::servers(), &args.name, args.force);
    println!(
        "{}: '{}' is stopped",
        Status::Ok.as_colored_str(),
        args.name
    );
}

/// Returns once the server is gone.
pub fn stop(servers: &Servers, name: &str, force: bool) {
    if force {
        return servers.kill(name).unwrap_or_else(|e| super::fail(e));
    }
    servers
        .connect(name)
        .and_then(|client| client.stop())
        .unwrap_or_else(|e| super::fail(e));
    eprintln!("{}: stopping '{name}'", Status::Task.for_stderr());
    let stopped = servers
        .wait_stopped(name, STOP_TIMEOUT)
        .unwrap_or_else(|e| super::fail(e));
    if !stopped {
        crate::cli::fail(format!(
            "'{name}' did not stop within {} seconds; it may still be saving the world\n\
             end it with `rml server stop {} --force`: what is not saved is lost",
            STOP_TIMEOUT.as_secs(),
            super::word(name),
        ));
    }
}
