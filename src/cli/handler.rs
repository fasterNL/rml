use crate::cli::Cli;
use crate::cli::commands::login::LoginCommands;
use crate::cli::commands::login::ms::MsCommands;
#[cfg(any(
    feature = "fabric",
    feature = "quilt",
    feature = "neoforge",
    feature = "forge"
))]
use crate::cli::commands::modloaders::ModloadersCommands;
#[cfg(feature = "fabric")]
use crate::cli::commands::modloaders::fabric::FabricCommands;
#[cfg(feature = "forge")]
use crate::cli::commands::modloaders::forge::ForgeCommands;
#[cfg(feature = "neoforge")]
use crate::cli::commands::modloaders::neoforge::NeoforgeCommands;
#[cfg(feature = "quilt")]
use crate::cli::commands::modloaders::quilt::QuiltCommands;
#[cfg(feature = "modrinth")]
use crate::cli::commands::modrinth::ModrinthCommands;
#[cfg(any(
    feature = "resman-mods",
    feature = "resman-resourcepacks",
    feature = "resman-shaders",
    feature = "resman-worlds",
    feature = "resman-screenshots",
    feature = "resman-servers",
    feature = "resman-plugins"
))]
use crate::cli::commands::resman::ResmanCommands;
#[cfg(feature = "resman-mods")]
use crate::cli::commands::resman::mods::ModsCommands;
#[cfg(feature = "resman-resourcepacks")]
use crate::cli::commands::resman::resourcepacks::ResourcepacksCommands;
#[cfg(feature = "resman-shaders")]
use crate::cli::commands::resman::shaders::ShaderCommands;
use crate::cli::commands::{self, Commands, versions::VersionsCommands};
use clap::Parser;

pub async fn handle_cli() -> bool {
    let args = Cli::parse();

    if args.version {
        let rmlib_mods = rmlib::available_modules()
            .iter()
            .map(|module| module.name)
            .collect::<Vec<_>>()
            .join(", ");
        let musutils_mods = musutils::available_modules()
            .iter()
            .map(|module| module.name)
            .collect::<Vec<_>>()
            .join(", ");

        println!(
            "{} {}\n{} {} ({})\n{} {} ({})\nv{}-{}-{}",
            env!("CARGO_PKG_NAME"),
            env!("CARGO_PKG_VERSION"),
            rmlib::NAME,
            rmlib::VERSION,
            rmlib_mods,
            musutils::NAME,
            musutils::VERSION,
            musutils_mods,
            env!("CARGO_PKG_VERSION"),
            rmlib::VERSION,
            musutils::VERSION,
        );
        return true;
    }

    if let Some(command) = args.command {
        if !matches!(command, Commands::Init { .. }) {
            crate::cli::preflight::warn_if_invalid_config();
        }

        match command {
            Commands::Completions { shell } => match shell {
                commands::CompletionShell::Bash => {
                    println!("source <(COMPLETE=bash rml)");
                }
                commands::CompletionShell::Zsh => {
                    println!("source <(COMPLETE=zsh rml)");
                }
                commands::CompletionShell::Fish => {
                    println!("COMPLETE=fish rml | source");
                }
                commands::CompletionShell::PowerShell => {
                    println!(
                        "$env:COMPLETE = 'powershell'; rml | Out-String | Invoke-Expression; Remove-Item Env:\\COMPLETE"
                    );
                }
            },
            Commands::Config { command } => commands::config::handle(command),
            #[cfg(feature = "discord")]
            Commands::Discord { command } => commands::discord::handle(command),
            Commands::Java(args) => commands::java::handle(args).await,
            Commands::Doctor { network, json } => commands::config::doctor(network, json).await,
            #[cfg(feature = "profiles")]
            Commands::Profiles(args) => commands::profiles::handle(args),
            Commands::Init { force } => {
                commands::init::handle(force);
            }
            Commands::Versions { subcommand } => match subcommand {
                VersionsCommands::FetchList(args) => {
                    let any_field_selected = args.show_id
                        || args.show_release_time
                        || args.show_time
                        || args.show_type
                        || args.show_url;

                    let (id, r_time, time, v_type, url) = if !any_field_selected {
                        (true, true, false, true, false)
                    } else {
                        (
                            args.show_id,
                            args.show_release_time,
                            args.show_time,
                            args.show_type,
                            args.show_url,
                        )
                    };

                    commands::versions::fetch_list::handle(
                        args.r#type,
                        args.page,
                        args.count,
                        args.json,
                        id,
                        r_time,
                        time,
                        v_type,
                        url,
                    )
                    .await;
                }
                VersionsCommands::Install(args) => {
                    commands::versions::install::handle(args).await;
                }
                VersionsCommands::Info(args) => commands::versions::info::handle(args).await,
                VersionsCommands::Remove(args) => commands::versions::remove::handle(args),
            },
            Commands::Run(args) => {
                commands::run::handler(args).await;
            }
            #[cfg(feature = "instances")]
            Commands::Instance { command } => commands::instance::handle(command).await,
            #[cfg(feature = "server")]
            Commands::Server { command } => commands::server::handle(command).await,
            Commands::UpdateCheck { json } => commands::update_check::handle(json).await,
            Commands::MenuEntry { remove } => commands::menu_entry::handle(remove),
            #[cfg(feature = "tui")]
            Commands::Tui(args) => crate::tui::run(args).await,
            #[cfg(feature = "gui")]
            // The window needs the main thread, which this is
            Commands::Gui(args) => {
                if let Err(e) = tokio::task::block_in_place(|| crate::gui::run(&args)) {
                    super::fail(e);
                }
            }
            #[cfg(all(windows, feature = "gui"))]
            Commands::Terminal { command } => match crate::gui::terminal::run(&command) {
                Ok(code) => std::process::exit(code),
                Err(e) => super::fail(e),
            },
            #[cfg(feature = "instances")]
            Commands::Crash(args) => commands::crash::handle(args),
            #[cfg(feature = "instances")]
            Commands::Clean(args) => commands::clean::handle(args),
            Commands::Verify(args) => commands::verify::handler(args).await,
            Commands::Login { subcommand } => match subcommand {
                #[cfg(feature = "ely")]
                LoginCommands::Ely(args) => {
                    commands::login::ely::handler(args).await;
                }
                LoginCommands::Ms(ms) => match ms.subcommand {
                    MsCommands::Login(args) => {
                        commands::login::ms::login::handler(args, ms.auth_path).await;
                    }
                    MsCommands::Refresh(args) => {
                        commands::login::ms::refresh::handler(args, ms.auth_path).await;
                    }
                    MsCommands::Data(args) => {
                        commands::login::ms::data::handler(args, ms.auth_path).await;
                    }
                    MsCommands::Logout(args) => {
                        commands::login::ms::logout::handler(args, ms.auth_path);
                    }
                },
            },
            #[cfg(any(
                feature = "resman-mods",
                feature = "resman-resourcepacks",
                feature = "resman-shaders",
                feature = "resman-worlds",
                feature = "resman-screenshots",
                feature = "resman-servers",
                feature = "resman-plugins"
            ))]
            Commands::Resman(r) => match r.subcommand {
                #[cfg(all(
                    feature = "resman-mods",
                    feature = "resman-resourcepacks",
                    feature = "resman-shaders",
                    feature = "resman-worlds"
                ))]
                ResmanCommands::Add(a) => commands::resman::detected::handle(a),
                #[cfg(feature = "resman-mods")]
                ResmanCommands::Mods(m) => match m.subcommand {
                    ModsCommands::Add(a) => commands::resman::mods::add(a),
                    ModsCommands::Remove(a) => commands::resman::mods::remove(a),
                    #[cfg(feature = "modrinth")]
                    ModsCommands::Update(a) => commands::resman::manage::update(a, ".jar").await,
                    ModsCommands::List(a) => {
                        commands::resman::mods::list::handler(a).await;
                    }
                    #[cfg(all(
                        feature = "instances",
                        feature = "modrinth",
                        not(feature = "server")
                    ))]
                    ModsCommands::Upgrade(a) => {
                        commands::resman::upgrade::handle(
                            a,
                            rmlib::extra::instances::UpgradeKind::Mods,
                        )
                        .await;
                    }
                    #[cfg(all(feature = "modrinth", feature = "server"))]
                    ModsCommands::Upgrade(a) => commands::resman::upgrade::mods(a).await,
                    ModsCommands::Info(a) => {
                        commands::resman::mods::info::handler(a).await;
                    }
                    ModsCommands::Lock(a) => commands::resman::mods::lock::handler(a),
                    ModsCommands::Enable(a) => {
                        commands::resman::mods::toggle::handler(
                            a,
                            commands::resman::mods::toggle::Action::Enable,
                        );
                    }
                    ModsCommands::Disable(a) => {
                        commands::resman::mods::toggle::handler(
                            a,
                            commands::resman::mods::toggle::Action::Disable,
                        );
                    }
                    ModsCommands::Toggle(a) => {
                        commands::resman::mods::toggle::handler(
                            a,
                            commands::resman::mods::toggle::Action::Toggle,
                        );
                    }
                },
                #[cfg(feature = "resman-plugins")]
                ResmanCommands::Plugins(p) => commands::resman::plugins::handle(p.subcommand).await,
                #[cfg(feature = "resman-resourcepacks")]
                ResmanCommands::Resourcepacks(rp) => match rp.subcommand {
                    ResourcepacksCommands::Enable(a) => {
                        commands::resman::resourcepacks::toggle::handle(a, Some(true))
                    }
                    ResourcepacksCommands::Disable(a) => {
                        commands::resman::resourcepacks::toggle::handle(a, Some(false))
                    }
                    ResourcepacksCommands::Toggle(a) => {
                        commands::resman::resourcepacks::toggle::handle(a, None)
                    }
                    ResourcepacksCommands::Add(a) => {
                        let dir = a
                            .directory("resourcepacks")
                            .unwrap_or_else(|e| crate::cli::fail(e));
                        if !commands::resman::add::copy(
                            &a.files,
                            &dir,
                            a.json,
                            rmlib::extra::resman::resourcepacks::add,
                        ) {
                            std::process::exit(1);
                        }
                    }
                    ResourcepacksCommands::Remove(a) => commands::resman::manage::remove(a, ".zip"),
                    #[cfg(feature = "modrinth")]
                    ResourcepacksCommands::Update(a) => {
                        commands::resman::manage::update(a, ".zip").await
                    }
                    #[cfg(all(feature = "instances", feature = "modrinth"))]
                    ResourcepacksCommands::Upgrade(a) => {
                        commands::resman::upgrade::handle(
                            a,
                            rmlib::extra::instances::UpgradeKind::ResourcePacks,
                        )
                        .await;
                    }
                    ResourcepacksCommands::List(a) => {
                        commands::resman::resourcepacks::list::handler(a).await;
                    }
                    ResourcepacksCommands::Info(a) => {
                        commands::resman::resourcepacks::info::handler(a).await;
                    }
                },
                #[cfg(feature = "resman-shaders")]
                ResmanCommands::Shaders(s) => match s.subcommand {
                    #[cfg(all(feature = "instances", feature = "modrinth"))]
                    ShaderCommands::Upgrade(a) => {
                        commands::resman::upgrade::handle(
                            a,
                            rmlib::extra::instances::UpgradeKind::Shaders,
                        )
                        .await;
                    }
                    ShaderCommands::Add(a) => {
                        let dir = a
                            .directory("shaderpacks")
                            .unwrap_or_else(|e| crate::cli::fail(e));
                        if !commands::resman::add::copy(
                            &a.files,
                            &dir,
                            a.json,
                            rmlib::extra::resman::shaders::add,
                        ) {
                            std::process::exit(1);
                        }
                    }
                    ShaderCommands::Remove(a) => commands::resman::shaders::remove::handle(a),
                    ShaderCommands::List(a) => commands::resman::shaders::list::handler(a).await,
                    ShaderCommands::Info(a) => commands::resman::shaders::info::handler(a).await,
                    ShaderCommands::Enable(a) => {
                        commands::resman::shaders::toggle::handle(a, Some(true))
                    }
                    ShaderCommands::Disable(a) => {
                        commands::resman::shaders::toggle::handle(a, Some(false))
                    }
                    ShaderCommands::Toggle(a) => commands::resman::shaders::toggle::handle(a, None),
                },
                #[cfg(feature = "resman-worlds")]
                ResmanCommands::Worlds(w) => commands::resman::worlds::handle(w.subcommand),
                #[cfg(feature = "resman-screenshots")]
                ResmanCommands::Screenshots(s) => {
                    commands::resman::screenshots::handle(s.subcommand)
                }
                #[cfg(feature = "resman-servers")]
                ResmanCommands::Servers(s) => commands::resman::servers::handle(s.subcommand),
            },
            #[cfg(feature = "ely")]
            Commands::Ely(args) => commands::ely::handle(args).await,
            #[cfg(feature = "curseforge")]
            Commands::Curseforge(args) => commands::curseforge::handle(args).await,
            #[cfg(feature = "modrinth")]
            Commands::Modrinth(m) => {
                let json = m.json;

                match m.subcommand {
                    ModrinthCommands::Search(args) => {
                        commands::modrinth::search::handler(args, json).await;
                    }
                    ModrinthCommands::Project(args) => {
                        commands::modrinth::project::handler(args, json).await;
                    }
                    ModrinthCommands::ProjectByHash(args) => {
                        commands::modrinth::project_by_hash::handler(args, json).await;
                    }
                    ModrinthCommands::Versions(args) => {
                        commands::modrinth::versions::handler(args, json).await;
                    }
                    ModrinthCommands::Version(args) => {
                        commands::modrinth::version::handler(args, json).await;
                    }
                    ModrinthCommands::VersionByHash(args) => {
                        commands::modrinth::version_by_hash::handler(args, json).await;
                    }
                    ModrinthCommands::Deps(args) => {
                        commands::modrinth::deps::handler(args, json).await;
                    }
                    ModrinthCommands::Members(args) => {
                        commands::modrinth::members::handler(args, json).await;
                    }
                    ModrinthCommands::User(args) => {
                        commands::modrinth::user::handler(args, json).await;
                    }
                    ModrinthCommands::UserProjects(args) => {
                        commands::modrinth::user_projects::handler(args, json).await;
                    }
                    ModrinthCommands::Team(args) => {
                        commands::modrinth::team::handler(args, json).await;
                    }
                    ModrinthCommands::Tags(args) => {
                        commands::modrinth::tags::handler(args, json).await;
                    }
                    ModrinthCommands::Install(args) => {
                        commands::modrinth::install::handler(args, json).await;
                    }
                    ModrinthCommands::InstallVersion(args) => {
                        commands::modrinth::install_version::handler(args, json).await;
                    }
                    ModrinthCommands::InstallMrpack(args) => {
                        commands::modrinth::install_mrpack::handler(args, json).await;
                    }
                    ModrinthCommands::InstallHash(args) => {
                        commands::modrinth::install_hash::handler(args, json).await;
                    }
                    ModrinthCommands::InstallDatapack(args) => {
                        commands::modrinth::install_datapack::handler(args, json).await;
                    }
                }
            }
            #[cfg(any(
                feature = "fabric",
                feature = "quilt",
                feature = "neoforge",
                feature = "forge"
            ))]
            Commands::Modloaders { subcommand } => match subcommand {
                #[cfg(feature = "fabric")]
                ModloadersCommands::Fabric { subcommand } => match subcommand {
                    FabricCommands::FetchList(args) => {
                        commands::modloaders::fabric::fetch_list::handler(args).await;
                    }
                    FabricCommands::Install(args) => {
                        commands::modloaders::fabric::install::handler(args).await;
                    }
                },
                #[cfg(feature = "quilt")]
                ModloadersCommands::Quilt { subcommand } => match subcommand {
                    QuiltCommands::FetchList(args) => {
                        commands::modloaders::quilt::fetch_list::handler(args).await;
                    }
                    QuiltCommands::Install(args) => {
                        commands::modloaders::quilt::install::handler(args).await;
                    }
                },
                #[cfg(feature = "neoforge")]
                ModloadersCommands::Neoforge { subcommand } => match subcommand {
                    NeoforgeCommands::FetchList(args) => {
                        commands::modloaders::neoforge::fetch_list::handler(args).await;
                    }
                    NeoforgeCommands::Install(args) => {
                        commands::modloaders::neoforge::install::handler(args).await;
                    }
                },
                #[cfg(feature = "forge")]
                ModloadersCommands::Forge { subcommand } => match subcommand {
                    ForgeCommands::FetchList(args) => {
                        commands::modloaders::forge::fetch_list::handler(args).await;
                    }
                    ForgeCommands::Install(args) => {
                        commands::modloaders::forge::install::handler(args).await;
                    }
                },
            },
        }
        true
    } else {
        false
    }
}
