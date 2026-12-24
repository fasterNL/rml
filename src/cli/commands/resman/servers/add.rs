use clap::Args;
use musutils::types::Status;

#[derive(Args, Debug, Clone)]
pub struct AddArgs {
    #[arg(help = "Name shown in the game's list")]
    pub name: String,

    #[arg(help = "HOST, HOST:PORT or [IPv6]:PORT")]
    pub address: String,

    #[command(flatten)]
    pub target: super::Target,
}

pub fn handle(args: AddArgs) {
    let (servers, label) = super::open_target(&args.target);
    let server = servers
        .add(&args.name, &args.address)
        .unwrap_or_else(|e| crate::cli::fail(e));
    println!(
        "{}: added '{}' ({}) to {label}",
        Status::Ok.as_colored_str(),
        server.name,
        server.address
    );
}
