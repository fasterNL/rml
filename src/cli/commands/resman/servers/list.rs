use clap::Args;

#[derive(Args, Debug, Clone)]
pub struct ListArgs {
    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,

    #[command(flatten)]
    pub target: super::Target,
}

pub fn handle(args: ListArgs) {
    let (servers, label) = super::open_target(&args.target);
    let list = servers.list().unwrap_or_else(|e| crate::cli::fail(e));
    if args.json {
        let out: Vec<_> = list
            .iter()
            .map(|server| {
                serde_json::json!({
                    "index": server.index,
                    "name": server.name,
                    "address": server.address,
                    "hidden": server.hidden,
                    "icon": server.icon,
                })
            })
            .collect();
        println!("{}", serde_json::Value::from(out));
        return;
    }
    if list.is_empty() {
        eprintln!("no servers in {label}");
    }
    for server in list {
        println!(
            "{}\t{}\t{}{}",
            server.index,
            super::shown(&server.name),
            super::shown(&server.address),
            if server.hidden { "\thidden" } else { "" }
        );
    }
}
