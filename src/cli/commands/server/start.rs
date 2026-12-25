use clap::Args;
use clap_complete::engine::ArgValueCompleter;

#[derive(Args, Debug)]
pub struct StartArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[arg(
        long,
        help = "Accept the Minecraft EULA (https://aka.ms/MinecraftEULA) if that was not done yet"
    )]
    pub accept_eula: bool,
}

pub async fn handle(args: StartArgs) {
    super::launch::start(&super::servers(), &args.name, args.accept_eula).await;
}

#[derive(Args, Debug)]
pub struct RestartArgs {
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

pub async fn restart(args: RestartArgs) {
    let servers = super::servers();
    let status = servers
        .status(&args.name)
        .unwrap_or_else(|e| super::fail(e));
    if status.state.is_active() {
        super::stop::stop(&servers, &args.name, args.force);
    }
    super::launch::start(&servers, &args.name, false).await;
}
