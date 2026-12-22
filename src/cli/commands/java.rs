use clap::{Args, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct JavaArgs {
    #[command(subcommand)]
    pub command: JavaCommand,
}

#[derive(Subcommand, Debug)]
pub enum JavaCommand {
    /// List Java runtimes managed by rml and detected on this system
    List {
        #[arg(short = 'j', long, help = "Print machine-readable JSON")]
        json: bool,
    },
    /// Install a runtime for a Java major version (for example `rml java install 21`)
    Install {
        #[arg(value_name = "MAJOR", value_parser = clap::value_parser!(u32).range(1..), add = clap_complete::engine::ArgValueCompleter::new(java_majors))]
        major: u32,
        #[arg(long, value_name = "COMPONENT", add = clap_complete::engine::ArgValueCompleter::new(java_components))]
        component: Option<String>,
        #[arg(
            long,
            value_enum,
            help = "Runtime source: Mojang or an OpenJDK build from Adoptium; Java 27 defaults to OpenJDK"
        )]
        provider: Option<JavaProviderArg>,
        #[arg(short = 'j', long, help = "Print machine-readable JSON")]
        json: bool,
    },
    /// Remove an rml-managed Java runtime by name or exact runtime version
    Remove {
        #[arg(value_name = "RUNTIME", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::managed_java_runtimes))]
        name: Option<String>,
        #[arg(
            long,
            value_name = "VERSION",
            help = "Remove the exact installed runtime version; may be used alone when unique"
        )]
        version: Option<String>,
        #[arg(short = 'j', long, help = "Print machine-readable JSON")]
        json: bool,
    },
    /// Check an installed runtime; --repair reinstalls an rml-managed runtime
    Verify {
        #[arg(value_name = "RUNTIME", add = clap_complete::engine::ArgValueCompleter::new(crate::cli::completion::java_runtimes))]
        name: String,
        #[arg(long, help = "Reinstall a damaged rml-managed runtime")]
        repair: bool,
        #[arg(long, value_name = "MAJOR", value_parser = clap::value_parser!(u32).range(1..), help = "Java major version needed when runtime metadata is missing")]
        major: Option<u32>,
        #[arg(long, value_enum, help = "Provider used to repair the runtime")]
        provider: Option<JavaProviderArg>,
        #[arg(short = 'j', long, help = "Print machine-readable JSON")]
        json: bool,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum JavaProviderArg {
    Mojang,
    Adoptium,
    Openjdk,
}

pub async fn handle(args: JavaArgs) {
    match args.command {
        JavaCommand::List { json } => list(json),
        JavaCommand::Install {
            component,
            major,
            provider,
            json,
        } => install(major, component.as_deref(), provider, json).await,
        JavaCommand::Remove {
            name,
            version,
            json,
        } => remove(name.as_deref(), version.as_deref(), json),
        JavaCommand::Verify {
            name,
            repair,
            major,
            provider,
            json,
        } => verify(&name, repair, major, provider, json).await,
    }
}

fn runtime_path() -> PathBuf {
    rmlib::core::config::Paths::load()
        .map(|paths| paths.runtime_pathbuf())
        .unwrap_or_else(|error| java_fail(format!("cannot load runtime path: {error}")))
}

fn list(json: bool) {
    let java = rmlib::core::java::available_java(&runtime_path());
    if json {
        let entries = java
            .into_iter()
            .map(|runtime| {
                serde_json::json!({
                    "name": runtime.name,
                    "kind": match runtime.kind {
                        rmlib::core::java::JavaKind::Managed => "managed",
                        rmlib::core::java::JavaKind::System => "system",
                    },
                    "version": runtime.version,
                    "executable": runtime.executable,
                })
            })
            .collect::<Vec<_>>();
        println!(
            "{}",
            serde_json::to_string_pretty(&entries).unwrap_or_default()
        );
        return;
    }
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
    ["8", "16", "17", "21", "25", "27"]
        .into_iter()
        .filter(|major| major.starts_with(current.to_string_lossy().as_ref()))
        .map(clap_complete::engine::CompletionCandidate::new)
        .collect()
}

async fn install(
    major: u32,
    component: Option<&str>,
    provider: Option<JavaProviderArg>,
    json: bool,
) {
    let provider = match provider.unwrap_or(if major == 27 {
        JavaProviderArg::Openjdk
    } else {
        JavaProviderArg::Mojang
    }) {
        JavaProviderArg::Mojang => rmlib::core::java::JavaProvider::Mojang,
        JavaProviderArg::Adoptium => rmlib::core::java::JavaProvider::Adoptium,
        JavaProviderArg::Openjdk => rmlib::core::java::JavaProvider::OpenJdk,
    };
    let component = component
        .map(str::to_owned)
        .or_else(|| match provider {
            rmlib::core::java::JavaProvider::Mojang => {
                rmlib::core::java::component_for_major(major).map(str::to_owned)
            }
            rmlib::core::java::JavaProvider::Adoptium => Some(format!("adoptium-java-{major}")),
            rmlib::core::java::JavaProvider::OpenJdk => Some(format!("openjdk-{major}")),
        })
        .unwrap_or_else(|| {
            java_fail(format!(
                "no default runtime component for Java {major}; pass --component"
            ))
        });
    let runtime = runtime_path();
    if !json {
        eprintln!(
            "{}: installing Java {major} as {component} into {}",
            musutils::types::Status::Task.as_colored_str(),
            runtime.display()
        );
    }
    let result = rmlib::core::java::install_java_runtime_with_provider(
        &component,
        major,
        provider,
        &runtime,
        |event| {
            if json {
                return;
            }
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
        },
    )
    .await;
    match result {
        Ok(result) if json => println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "component": component,
                "major": major,
                "executable": result.executable,
                "already_installed": result.already_installed,
            }))
            .unwrap_or_default()
        ),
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

fn remove(name: Option<&str>, version: Option<&str>, json: bool) {
    let removed = rmlib::core::java::remove_java_runtime(name, version, &runtime_path())
        .unwrap_or_else(|error| java_fail(error));
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&removed).unwrap_or_default()
        );
    } else {
        eprintln!(
            "{}: removed Java runtime {} ({})",
            musutils::types::Status::Ok.as_colored_str(),
            removed.name,
            removed.version
        );
    }
}

async fn verify(
    name: &str,
    repair: bool,
    major: Option<u32>,
    provider: Option<JavaProviderArg>,
    json: bool,
) {
    let runtime = runtime_path();
    let provider = provider.unwrap_or_else(|| {
        if name.starts_with("adoptium-java-") {
            JavaProviderArg::Adoptium
        } else if name.starts_with("openjdk-") {
            JavaProviderArg::Openjdk
        } else {
            JavaProviderArg::Mojang
        }
    });
    let provider = match provider {
        JavaProviderArg::Mojang => rmlib::core::java::JavaProvider::Mojang,
        JavaProviderArg::Adoptium => rmlib::core::java::JavaProvider::Adoptium,
        JavaProviderArg::Openjdk => rmlib::core::java::JavaProvider::OpenJdk,
    };
    if repair && !json {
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
    let report = rmlib::core::java::verify_java_with_provider(
        name,
        &runtime,
        repair,
        major,
        provider,
        |event| {
            if json {
                return;
            }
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
        },
    )
    .await
    .unwrap_or_else(|error| java_fail(error));
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
        if !report.missing.is_empty() || !report.corrupt.is_empty() {
            std::process::exit(1);
        }
        return;
    }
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

#[cfg(test)]
mod tests {
    use super::java_majors;
    use std::ffi::OsStr;

    #[test]
    fn java_major_completion_includes_27() {
        let values = java_majors(OsStr::new("27"));
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].get_value(), OsStr::new("27"));
    }
}
