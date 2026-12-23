use clap::Args;

#[derive(Args, Debug)]
pub struct ListArgs {
    #[arg(short, long, help = "Print machine-readable JSON output")]
    pub json: bool,
}

pub fn handle(args: ListArgs) {
    let instances = super::instances();
    let names = instances.names().unwrap_or_else(|e| crate::cli::fail(e));
    let all = names.iter().map(|name| (name, instances.get(name)));
    if args.json {
        let out: Vec<_> = all
            .map(|(name, found)| match found {
                Ok(instance) => super::json(&instance),
                Err(e) => serde_json::json!({"name": name, "error": e.to_string()}),
            })
            .collect();
        println!("{}", serde_json::Value::from(out));
        return;
    }
    if names.is_empty() {
        eprintln!("no instances in {}", instances.root().display());
    }
    for (name, found) in all {
        match found {
            Ok(instance) => println!("{name}\t{}", super::summary(&instance)),
            Err(e) => println!("{name}\tbroken: {e}"),
        }
    }
}
