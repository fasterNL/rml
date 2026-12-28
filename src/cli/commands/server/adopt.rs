//! `rml server adopt`: a server of a directory with a jar of the user's own.

use clap::Args;
use clap_complete::engine::ArgValueCompleter;
use musutils::types::Status;
use rmlib::extra::server::{
    FoundServer, Properties, ServerConfig, ServerError, Servers, guess_version,
};

#[derive(Args, Debug)]
pub struct AdoptArgs {
    #[arg(help = "Name of a directory in the servers directory that has a server jar",
        add = ArgValueCompleter::new(crate::cli::completion::found_servers)
    )]
    pub name: String,

    #[arg(
        long = "version",
        value_name = "VERSION",
        help = "Minecraft version ID (default: guessed from the jar or the directory)",
        add = ArgValueCompleter::new(crate::cli::completion::installed_versions)
    )]
    pub version_id: Option<String>,

    #[arg(
        long,
        value_name = "FILENAME",
        help = "The server jar in the directory (default: the only one)"
    )]
    pub jar: Option<String>,

    #[arg(
        long,
        value_enum,
        value_name = "VALUE",
        help = "What the jar loads, for its mods or plugins (default: found out)"
    )]
    pub loads: Option<super::Loads>,

    #[arg(
        long,
        help = "Accept the Minecraft EULA (https://aka.ms/MinecraftEULA) without being asked"
    )]
    pub accept_eula: bool,

    #[command(flatten)]
    pub settings: super::settings::SettingsArgs,
}

fn find(servers: &Servers, name: &str) -> FoundServer {
    let found = servers.found().unwrap_or_else(|e| super::fail(e));
    if let Some(found) = found.into_iter().find(|f| f.name == name) {
        return found;
    }
    if servers.get(name).is_ok() {
        super::fail(ServerError::AlreadyExists(name.to_string()));
    }
    crate::cli::fail(format!(
        "there is no directory '{}' with a server jar in {}",
        super::shown(name),
        servers.root().display()
    ))
}

fn jar_of(found: &FoundServer, chosen: Option<String>) -> String {
    let list = || {
        let jars: Vec<String> = found.jars.iter().map(|jar| super::shown(jar)).collect();
        jars.join(", ")
    };
    match chosen {
        Some(jar) if found.jars.contains(&jar) => jar,
        Some(jar) => crate::cli::fail(format!(
            "there is no {} in the directory; it has: {}",
            super::shown(&jar),
            list()
        )),
        None if found.jars.len() == 1 => found.jars[0].clone(),
        None => crate::cli::fail(format!(
            "there are several jars, choose one with --jar: {}",
            list()
        )),
    }
}

pub async fn handle(mut args: AdoptArgs) {
    let icon = args.settings.icon.take();
    if let Some(icon) = &icon {
        crate::icons::check(icon);
    }
    let servers = super::servers();
    let found = find(&servers, &args.name);
    let jar = jar_of(&found, args.jar);
    let version = args
        .version_id
        .or_else(|| guess_version(&found.dir.join(&jar)))
        .or_else(|| found.version.clone())
        .unwrap_or_else(|| {
            crate::cli::fail("the Minecraft version cannot be told: pass --version")
        });
    let mut config = ServerConfig::new(version);
    // Checked before anything is written
    let changes = args.settings.touches_properties();
    let file = found.dir.join("server.properties");
    let mut properties = if file.exists() {
        Properties::read(&file).unwrap_or_else(|e| super::fail(e))
    } else {
        Properties::new_server()
    };
    args.settings.clone().store(&mut config, &mut properties);
    if changes {
        properties.port().unwrap_or_else(|e| super::fail(e));
    }
    let accepted = Properties::read(&found.dir.join("eula.txt")).is_ok_and(|eula| {
        eula.get("eula")
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
    });
    if !accepted {
        super::ask_eula(args.accept_eula);
    }

    let mut server = servers
        .adopt(&found.name, &config, &jar)
        .unwrap_or_else(|e| super::fail(e));
    // From here the directory stays whatever happens: it is the user's
    let stored = (|| {
        if changes {
            let mut properties = server.properties()?;
            args.settings.store(&mut server.config, &mut properties);
            server.save_properties(&properties)?;
        }
        if !accepted {
            server.accept_eula()?;
        }
        if let Some(loads) = args.loads {
            servers.set_content(&server.name, loads.content())?;
        }
        match &icon {
            Some(icon) => super::set_icon(&servers, &server.name, Some(icon)),
            None => Ok(()),
        }
    })();
    let done = match stored {
        Ok(()) => super::launch::install(&servers, &server.name).await,
        failed => failed,
    };
    if let Err(e) = done {
        super::warn(format!(
            "'{}' is a server now, but not ready: fix what is wrong and run `rml server start {}`",
            super::shown(&server.name),
            super::shown(&super::word(&server.name))
        ));
        super::fail(e);
    }
    println!(
        "{}: set up '{}' (Minecraft {}, {}) in {}; start it with `rml server start {}`",
        Status::Ok.as_colored_str(),
        super::shown(&server.name),
        super::shown(&server.config.version_id),
        super::shown(&jar),
        super::shown(&server.dir.display().to_string()),
        super::shown(&super::word(&server.name)),
    );
    super::warn_if_open(&server);
}
