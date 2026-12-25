use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;

#[derive(Args, Debug)]
pub struct EditArgs {
    #[arg(help = "Name of the server",
        add = ArgValueCompleter::new(crate::cli::completion::own_servers)
    )]
    pub name: String,

    #[command(flatten)]
    pub settings: super::settings::SettingsArgs,

    #[arg(
        long,
        value_name = "KEY",
        help = "Put back the default of a property, or of ram, java, jvm-args or auto-restart; may be repeated",
        add = ArgValueCompleter::new(crate::cli::completion::server_property_names)
    )]
    pub unset: Vec<String>,
}

pub fn handle(args: EditArgs) {
    let servers = super::servers();
    let mut server = servers.get(&args.name).unwrap_or_else(|e| super::fail(e));
    let mut properties = server.properties().unwrap_or_else(|e| super::fail(e));
    for key in &args.unset {
        match key.as_str() {
            "ram" => server.config.ram = None,
            "java" => server.config.java = None,
            "jvm-args" => server.config.jvm_args = None,
            "auto-restart" => server.config.auto_restart = false,
            key => {
                if !properties.remove(key) {
                    super::warn(format!("{key} is not set in server.properties"));
                }
            }
        }
    }
    args.settings.store(&mut server.config, &mut properties);
    // Checked before either file is written
    properties.port().unwrap_or_else(|e| super::fail(e));
    servers
        .save(&server)
        .and_then(|()| server.save_properties(&properties))
        .unwrap_or_else(|e| super::fail(e));
    println!("{}: saved '{}'", Status::Ok.as_colored_str(), server.name);
    super::warn_if_open(&server);
    if super::is_running(&servers, &server.name) {
        eprintln!(
            "{}: it runs with the old settings until `rml server restart {}`",
            Status::Inf.for_stderr(),
            super::word(&server.name)
        );
    }
}
