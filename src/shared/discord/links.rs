//! Addresses of pages and pictures. What comes from outside is encoded in them.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use rmlib::core::run::ServerAddress;

pub const RML: &str = "https://github.com/musdev13/rml";
/// The site does not show the address yet. A browser keeps what follows the `#` to itself.
const JOIN: &str = "https://apponela.github.io/rml-landing/";
const DEFAULT_PORT: u16 = 25565;

pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            byte => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The port is only told at this computer, where it tells servers apart.
pub fn shown(server: &ServerAddress) -> String {
    let host = server.host.trim_end_matches('.');
    let here = match host.parse::<IpAddr>() {
        Ok(address) => address.is_loopback(),
        Err(_) => host.eq_ignore_ascii_case("localhost"),
    };
    let port = server.port.filter(|_| here);
    let host = server.host.clone();
    ServerAddress { host, port }.to_string()
}

pub fn is_same(one: &ServerAddress, other: &ServerAddress) -> bool {
    let key = |server: &ServerAddress| {
        let host = server.host.trim_end_matches('.').to_lowercase();
        // The same address can be written in several ways
        let host = host.parse::<IpAddr>().map_or(host, |ip| ip.to_string());
        (host, server.port.unwrap_or(DEFAULT_PORT))
    };
    key(one) == key(other)
}

/// What a player has to type: without the port if it is the usual one.
fn address(server: &ServerAddress) -> String {
    let port = server.port.filter(|port| *port != DEFAULT_PORT);
    let host = server.host.clone();
    ServerAddress { host, port }.to_string()
}

pub fn head(nickname: &str) -> String {
    format!("https://mc-heads.net/avatar/{}", encode(nickname))
}

pub fn server_icon(server: &ServerAddress) -> Option<String> {
    let address = encode(&address(server));
    is_public(&server.host).then(|| format!("https://api.mcsrvstat.us/icon/{address}"))
}

pub fn join(server: &ServerAddress, version: &str) -> Option<String> {
    let address = encode(&address(server));
    let version = encode(version);
    is_public(&server.host).then(|| format!("{JOIN}#address={address}&version={version}"))
}

pub fn modpack(slug: &str) -> String {
    format!("https://modrinth.com/modpack/{}", encode(slug))
}

/// By number: a page by nickname can belong to somebody else.
pub fn profile(id: u64) -> String {
    format!("https://ely.by/u{id}")
}

/// Whether others could reach it.
fn is_public(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(address)) => return is_public_v4(address),
        Ok(IpAddr::V6(address)) => return is_public_v6(address),
        Err(_) => {}
    }
    let Some((_, last)) = host.rsplit_once('.') else {
        return false;
    };
    let local = [
        "local",
        "localhost",
        "localdomain",
        "lan",
        "home",
        "internal",
        "intranet",
        "arpa",
        "test",
        "invalid",
    ];
    // `127.1` and `0x7f.1` are addresses too
    !local.contains(&last)
        && last
            .chars()
            .any(|c| c.is_ascii_alphabetic() || !c.is_ascii())
        && !last.starts_with("0x")
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, ..] = address.octets();
    !(address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_documentation()
        || address.is_multicast()
        || a == 0
        // Shared by the customers of a provider, and used by VPNs
        || (a == 100 && (64..128).contains(&b))
        || a >= 240)
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    if let Some(address) = address.to_ipv4_mapped() {
        return is_public_v4(address);
    }
    !(address.is_loopback()
        || address.is_unspecified()
        || address.is_unique_local()
        || address.is_unicast_link_local()
        || address.is_multicast())
}
