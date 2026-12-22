use clap::{Args, Subcommand};
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct JavaArgs {
    #[command(subcommand)]
    pub command: JavaCommand,
}

#[derive(Subcommand, Debug)]
pub enum JavaCommand {
    /// List Java runtimes managed by rml and detected on this system
    List,
    /// Install a runtime for a Java major version (for example `rml java install 21`)
    Install {
        #[arg(value_name = "MAJOR", value_parser = clap::value_parser!(u32).range(1..), add = clap_complete::engine::ArgValueCompleter::new(java_majors))]
        major: u32,
        #[arg(long, value_name = "COMPONENT", add = clap_complete::engine::ArgValueCompleter::new(java_components))]
        component: Option<String>,
    },
    /// Remove an rml-managed Java runtime
    Remove {
        #[arg(value_name = "RUNTIME", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::managed_java_runtimes))]
        name: String,
    },
    /// Check an installed runtime; --repair reinstalls an rml-managed runtime
    Verify {
        #[arg(value_name = "RUNTIME", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::java_runtimes))]
        name: String,
        #[arg(long, help = "Reinstall a damaged rml-managed runtime")]
        repair: bool,
        #[arg(long, value_name = "MAJOR", value_parser = clap::value_parser!(u32).range(1..), help = "Java major version needed when runtime metadata is missing")]
        major: Option<u32>,
    },
}

pub async fn handle(args: JavaArgs) {
    match args.command {
        JavaCommand::List => list(),
        JavaCommand::Install { component, major } => install(major, component.as_deref()).await,
        JavaCommand::Remove { name } => remove(&name),
        JavaCommand::Verify {
            name,
            repair,
            major,
        } => verify(&name, repair, major).await,
    }
}

fn runtime_path() -> PathBuf {
    rmlib::core::config::Paths::load()
        .map(|paths| paths.runtime_pathbuf())
        .unwrap_or_else(|error| java_fail(format!("cannot load runtime path: {error}")))
}

fn list() {
    let java = rmlib::core::java::available_java(&runtime_path());
    if java.is_empty() {
        println!(
            "{}: no Java runtimes found",
            musutils::types::Status::Warn.as_colored_str()
        );
        return;
    }
    let name_width = java
        .iter()
        .map(|entry| entry.name.len())
        .max()
        .unwrap_or(7)
        .max(7);
    let version_width = java
        .iter()
        .map(|entry| entry.version.len())
        .max()
        .unwrap_or(7)
        .max(7);
    println!(
        "{}: Java runtimes",
        musutils::types::Status::Task.as_colored_str()
    );
    println!(
        "{:<name_width$}  {:<10}  {:<version_width$}  EXECUTABLE",
        "RUNTIME", "SOURCE", "VERSION"
    );
    println!("{}", "─".repeat(name_width + version_width + 24));
    for runtime in java {
        let source = match runtime.kind {
            rmlib::core::java::JavaKind::Managed => "rml",
            rmlib::core::java::JavaKind::System => "system",
        };
        println!(
            "{:<name_width$}  {:<10}  {:<version_width$}  {}",
            runtime.name,
            source,
            runtime.version,
            runtime.executable.display()
        );
    }
}

fn java_components(current: &std::ffi::OsStr) -> Vec<clap_complete::engine::CompletionCandidate> {
    [
        "jre-legacy",
        "java-runtime-alpha",
        "java-runtime-beta",
        "java-runtime-gamma",
        "java-runtime-delta",
        "java-runtime-epsilon",
    ]
    .into_iter()
    .filter(|name| name.starts_with(current.to_string_lossy().as_ref()))
    .map(clap_complete::engine::CompletionCandidate::new)
    .collect()
}

fn java_majors(current: &std::ffi::OsStr) -> Vec<clap_complete::engine::CompletionCandidate> {
    ["8", "16", "17", "21", "25"]
        .into_iter()
        .filter(|major| major.starts_with(current.to_string_lossy().as_ref()))
        .map(clap_complete::engine::CompletionCandidate::new)
        .collect()
}

async fn install(major: u32, component: Option<&str>) {
    let component = component
        .map(str::to_owned)
        .or_else(|| rmlib::core::java::component_for_major(major).map(str::to_owned))
        .unwrap_or_else(|| {
            java_fail(format!(
                "no default runtime component for Java {major}; pass --component"
            ))
        });
    let runtime = runtime_path();
    eprintln!(
        "{}: installing Java {major} as {component} into {}",
        musutils::types::Status::Task.as_colored_str(),
        runtime.display()
    );
    let result = rmlib::core::java::install_java_runtime(&component, major, &runtime, |event| {
        if let rmlib::core::version::install::InstallEvent::Progress {
            stage: rmlib::core::version::install::InstallStage::Java,
            done,
            total,
            errors,
        } = event
        {
            eprint!(
                "\r{}: Java runtime files: {done}/{total}",
                musutils::types::Status::Inf.as_colored_str()
            );
            if errors > 0 {
                eprint!(" ({errors} failed)");
            }
            if done >= total {
                eprintln!();
            }
        }
    })
    .await;
    match result {
        Ok(result) if result.already_installed => eprintln!(
            "{}: {component} is already installed at {}",
            musutils::types::Status::Ok.as_colored_str(),
            result.executable.display()
        ),
        Ok(result) => eprintln!(
            "{}: installed {component} at {}",
            musutils::types::Status::Ok.as_colored_str(),
            result.executable.display()
        ),
        Err(error) => java_fail(error),
    }
}

fn remove(name: &str) {
    rmlib::core::java::remove_java(name, &runtime_path()).unwrap_or_else(|error| java_fail(error));
    eprintln!(
        "{}: removed Java runtime {name}",
        musutils::types::Status::Ok.as_colored_str()
    );
}

async fn verify(name: &str, repair: bool, major: Option<u32>) {
    let runtime = runtime_path();
    if repair {
        eprintln!(
            "{}: checking Java runtime {name}",
            musutils::types::Status::Task.as_colored_str()
        );
        eprintln!(
            "{}: runtime directory: {}",
            musutils::types::Status::Inf.as_colored_str(),
            runtime.join(name).display()
        );
    }
    let report = rmlib::core::java::verify_java(name, &runtime, repair, major, |event| {
        if let rmlib::core::version::install::InstallEvent::Progress {
            stage: rmlib::core::version::install::InstallStage::Java,
            done,
            total,
            errors,
        } = event
        {
            eprint!(
                "\r{}: Java runtime files: {done}/{total}",
                musutils::types::Status::Inf.as_colored_str()
            );
            if errors > 0 {
                eprint!(" ({errors} failed)");
            }
            if done >= total {
                eprintln!();
            }
        }
    })
    .await
    .unwrap_or_else(|error| java_fail(error));
    if report.missing.is_empty() && report.corrupt.is_empty() {
        eprintln!(
            "{}: Java runtime {} is healthy{}",
            musutils::types::Status::Ok.as_colored_str(),
            report.name,
            if report.repaired { " (repaired)" } else { "" }
        );
    } else {
        eprintln!(
            "{}: Java runtime {} has problems",
            musutils::types::Status::Err.as_colored_str(),
            report.name
        );
        for path in report.missing {
            eprintln!("  missing: {}", path.display());
        }
        for path in report.corrupt {
            eprintln!("  corrupt: {}", path.display());
        }
        std::process::exit(1);
    }
}

fn java_fail(error: impl std::fmt::Display) -> ! {
    eprintln!("{}: {error}", musutils::types::Status::Err.as_colored_str());
    std::process::exit(1)
}
