//! Your own servers: what both interfaces do with them.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use rmlib::extra::server::{Server, ServerContent, Servers};

use super::command::Invocation;
use super::content::{self, ContentRow};
use super::text::{clean_lines, sanitize};
use super::{Outcome, error, process};

/// How many lines of what `rml server` printed are kept.
const PRINTED: usize = 40;

/// Something `rml server` is asked to do with a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostAction {
    Start { accept_eula: bool },
    Stop,
    Restart,
    Kill,
}

impl HostAction {
    pub fn doing(self) -> &'static str {
        match self {
            Self::Start { .. } => "starting",
            Self::Stop => "stopping",
            Self::Restart => "restarting",
            Self::Kill => "ending",
        }
    }

    pub fn args(self, name: &str) -> Vec<String> {
        let words: &[&str] = match self {
            Self::Start { accept_eula: false } => &["start"],
            Self::Start { accept_eula: true } => &["start", "--accept-eula"],
            Self::Stop => &["stop"],
            Self::Restart => &["restart"],
            Self::Kill => &["stop", "--force"],
        };
        let words = ["server"].iter().chain(words).copied();
        let words = words.chain(["--", name]);
        words.map(str::to_string).collect()
    }
}

/// An address that others type to join a server, and whose network it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
    pub address: String,
    /// The network adapter; empty if it is not known.
    pub adapter: String,
    /// The program of its virtual network, such as `ZeroTier`.
    pub vpn: Option<&'static str>,
}

impl Reach {
    /// `ZeroTier, zt6q3klagi`, or `local network, wlan0`.
    pub fn network(&self) -> String {
        let kind = self.vpn.unwrap_or("local network");
        if self.adapter.is_empty() {
            kind.into()
        } else {
            format!("{kind}, {}", self.adapter)
        }
    }
}

/// Where others reach the server: in the usual network first, in VPNs last.
pub fn reach(server: &Server) -> Outcome<Vec<Reach>> {
    let networks = server.network_addresses().map_err(error)?;
    let mut found: Vec<Reach> = networks
        .into_iter()
        .map(|(network, address)| Reach {
            address: address.to_string(),
            adapter: sanitize(&network.adapter),
            vpn: network.vpn,
        })
        .collect();
    // One of `server-ip` that no adapter has, or of IPv6
    for address in server.lan_addresses().map_err(error)? {
        let address = address.to_string();
        if found.iter().all(|one| one.address != address) {
            found.push(Reach {
                address,
                adapter: String::new(),
                vpn: None,
            });
        }
    }
    Ok(found)
}

/// What the jar of a custom server can be said to load, as it is listed.
#[cfg_attr(not(feature = "tui"), allow(dead_code))]
pub fn loads_label(content: Option<ServerContent>) -> &'static str {
    match content {
        None => "Automatic",
        Some(ServerContent::Mods) => "Mods (loader not known)",
        Some(ServerContent::Plugins) => "Plugins (Bukkit and Spigot)",
        Some(ServerContent::Of(core)) => core.title(),
        Some(_) => "Unknown",
    }
}

/// The mods or plugins of a server, sorted by name.
pub fn content_rows(server: &Server) -> Outcome<Vec<ContentRow>> {
    let content = server.content().map_err(error)?;
    let mut rows = match content.map(|content| content.dir()) {
        Some("mods") => content::mod_rows(&server.dir.join("mods"))?,
        #[cfg(feature = "resman-plugins")]
        Some("plugins") => content::plugin_rows(&server.dir.join("plugins"))?,
        _ => Vec::new(),
    };
    rows.sort_by_cached_key(|row| {
        let name = if row.name.is_empty() {
            &row.file
        } else {
            &row.name
        };
        name.to_lowercase()
    });
    Ok(rows)
}

/// Switches a mod or a plugin, told apart by its folder.
pub fn toggle(path: &Path) -> Outcome<(PathBuf, bool)> {
    #[cfg(feature = "resman-plugins")]
    if path.parent().is_some_and(|dir| dir.ends_with("plugins")) {
        return rmlib::extra::resman::plugins::toggle(path).map_err(error);
    }
    rmlib::extra::resman::mods::toggle(path).map_err(error)
}

/// A running server does not see a change of its files.
pub fn restart_note(servers: &Servers, name: &str) -> &'static str {
    match servers.status(name) {
        Ok(status) if status.state.is_active() => "; restart the server to apply it",
        _ => "",
    }
}

/// Runs `rml server …` in a session of its own, which outlives the interface and
/// its terminal: what it starts must not be ended with us. On failure these are
/// the last lines it printed.
pub async fn run(name: &str, action: HostAction) -> Result<(), Vec<String>> {
    let failed = |e: std::io::Error| vec![format!("cannot run rml: {}", error(e))];
    let mut output = tempfile::tempfile().map_err(failed)?;
    let mut command = process::rml(&Invocation::new(action.args(name))).map_err(failed)?;
    command
        .stdin(Stdio::null())
        .stdout(output.try_clone().map_err(failed)?)
        .stderr(output.try_clone().map_err(failed)?);
    detach(&mut command);
    let status = command.status().await.map_err(failed)?;
    if status.success() {
        return Ok(());
    }
    let mut bytes = Vec::new();
    let read = output
        .seek(SeekFrom::Start(0))
        .and_then(|_| output.read_to_end(&mut bytes));
    read.map_err(failed)?;
    let lines = clean_lines(&String::from_utf8_lossy(&bytes));
    let skipped = lines.len().saturating_sub(PRINTED);
    Err(lines[skipped..].to_vec())
}

#[cfg(unix)]
fn detach(command: &mut tokio::process::Command) {
    // SAFETY: `setsid` may be called between fork and exec
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(windows)]
fn detach(command: &mut tokio::process::Command) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    command.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
}

#[cfg(not(any(unix, windows)))]
fn detach(_command: &mut tokio::process::Command) {}
