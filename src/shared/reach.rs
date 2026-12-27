//! Where others reach a server of one's own.

use rmlib::extra::server::Server;

use super::text::sanitize;
use super::{Outcome, error};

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
