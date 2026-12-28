//! The name a server has in the list of the game.

use std::path::Path;

use rmlib::core::run::ServerAddress;
use rmlib::extra::resman::servers::Servers;

use super::links;

/// What the game calls a server that was given no name.
pub const USUAL: &str = "Minecraft Server";

pub fn name_of(dir: &Path, server: &ServerAddress) -> String {
    let listed = Servers::at(dir).list().unwrap_or_default();
    let here = listed.into_iter().filter(|one| {
        let address = one.address.parse::<ServerAddress>();
        address.is_ok_and(|address| links::is_same(&address, server))
    });
    let mut names = here.map(|one| without_colors(&one.name).trim().to_string());
    let name = names.find(|name| !name.is_empty());
    name.unwrap_or_else(|| USUAL.into())
}

pub fn without_address<'a>(name: &'a str, server: &ServerAddress) -> &'a str {
    let lower = name.to_lowercase();
    let host = server.host.trim_end_matches('.').to_lowercase();
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | ':');
    let tells = lower.contains(&host) || lower.split(|c| !is_word(c)).any(is_address);
    if tells { USUAL } else { name }
}

fn without_colors(name: &str) -> String {
    let mut out = String::new();
    let mut chars = name.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else if !c.is_control() {
            out.push(c);
        }
    }
    out
}

fn is_address(word: &str) -> bool {
    let word = word.trim_matches(['.', '-', ':']);
    let Ok(ServerAddress { host, port }) = word.parse() else {
        return false;
    };
    let is_name = |last: &str| last.len() > 1 && last.chars().all(char::is_alphabetic);
    port.is_some()
        || host == "localhost"
        || host.parse::<std::net::IpAddr>().is_ok()
        || host.rsplit_once('.').is_some_and(|(_, last)| is_name(last))
}
