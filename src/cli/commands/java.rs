use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct JavaArgs {
    #[command(subcommand)]
    pub command: JavaCommand,
}

#[derive(Subcommand, Debug)]
pub enum JavaCommand {
    /// List Java runtimes managed by rml and detected on this system
    List,
}

pub fn handle(args: JavaArgs) {
    match args.command {
        JavaCommand::List => list(),
    }
}

fn list() {
    let runtime_path = rmlib::core::config::Paths::load()
        .map(|paths| paths.runtime_pathbuf())
        .unwrap_or_else(|error| {
            eprintln!(
                "{}: cannot load runtime path: {error}",
                musutils::types::Status::Err.as_colored_str()
            );
            std::process::exit(1);
        });
    let java = rmlib::core::java::available_java(&runtime_path);
    if java.is_empty() {
        println!(
            "{}: no Java runtimes found",
            musutils::types::Status::Warn.as_colored_str()
        );
        return;
    }
    println!(
        "{}: Java runtimes",
        musutils::types::Status::Task.as_colored_str()
    );
    for runtime in java {
        let source = match runtime.kind {
            rmlib::core::java::JavaKind::Managed => "rml runtime",
            rmlib::core::java::JavaKind::System => "system",
        };
        println!(
            "{}  {} ({source}, {})\n{}  {}",
            musutils::types::Status::Note.as_colored_str(),
            runtime.name,
            runtime.version,
            musutils::types::Status::Inf.as_colored_str(),
            runtime.executable.display()
        );
    }
}
