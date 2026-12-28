//! What a form accepts, said next to the field before anything is made or started.

use rmlib::core::run::{is_env_name, split_args};
use rmlib::extra::instances::{InstanceError, validate_name};

use super::strings;
use crate::shared::command::for_shell;
use crate::shared::text::sanitize;

/// Memory as `--ram` takes it, with `G` or `M`; a number alone means gigabytes.
pub fn memory(text: &str) -> Option<String> {
    let text = text.trim();
    let number = text.strip_suffix(['G', 'M', 'g', 'm']);
    let digits = number.unwrap_or(text);
    let fits =
        digits.bytes().all(|b| b.is_ascii_digit()) && digits.parse::<u32>().is_ok_and(|n| n > 0);
    fits.then(|| match number {
        Some(_) => text.to_string(),
        None => format!("{text}G"),
    })
}

/// What is wrong with a name for a new instance; `taken` are those there are.
pub fn name_error(name: &str, taken: &[String]) -> Option<String> {
    if name.trim().is_empty() {
        return Some(strings::name_empty().into());
    }
    if let Err(e) = validate_name(name) {
        return Some(match e {
            InstanceError::InvalidName { reason, .. } => strings::name_refused(reason),
            e => crate::shared::error(e),
        });
    }
    let wanted = name.to_lowercase();
    let same = taken.iter().find(|other| other.to_lowercase() == wanted);
    same.map(|other| strings::name_taken(&sanitize(other)))
}

/// `WIDTHxHEIGHT`, or nothing for an empty field.
pub fn window(text: &str) -> Result<Option<(u32, u32)>, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let side = |side: &str| side.trim().parse().ok().filter(|side| *side > 0);
    let size = text
        .split_once(['x', 'X'])
        .and_then(|(width, height)| Some((side(width)?, side(height)?)));
    size.map(Some).ok_or(strings::window_wrong())
}

/// One `KEY=VALUE` on each line.
pub fn env_lines(text: &str) -> Result<Vec<(String, String)>, String> {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines
        .map(|line| match line.split_once('=') {
            Some((name, value)) if is_env_name(name) => Ok((name.to_string(), value.to_string())),
            _ => Err(strings::env_wrong(&sanitize(line))),
        })
        .collect()
}

/// Arguments with a quote that is not closed.
pub fn args_error(text: &str) -> Option<String> {
    let error = split_args(text).err()?;
    Some(crate::shared::error(error))
}

/// The command line of a terminal that does the same, with secrets hidden.
pub fn command_line(args: &[String]) -> String {
    let mut words = vec!["rml".to_string()];
    for arg in args {
        let shown = match arg.split_once('=') {
            Some((flag @ ("--token" | "--uuid" | "--xuid"), _)) => format!("{flag}=••••"),
            Some((flag, value)) if flag.starts_with("--") => format!("{flag}={}", for_shell(value)),
            _ => for_shell(arg),
        };
        words.push(shown);
    }
    sanitize(&words.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_has_no_upper_limit() {
        for (typed, meant) in [("24", "24G"), (" 64g ", "64g"), ("3500M", "3500M")] {
            assert_eq!(memory(typed).as_deref(), Some(meant));
        }
        for wrong in ["", "0", "G", "-4G", "4.5G", "4 G", "lots"] {
            assert_eq!(memory(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn what_a_form_refuses() {
        let taken = vec!["Fun".to_string()];
        assert!(name_error("", &taken).is_some());
        assert!(name_error("a/b", &taken).is_some());
        assert!(name_error("fun", &taken).is_some());
        assert_eq!(name_error("More fun", &taken), None);
        assert_eq!(window(" 1280x720 "), Ok(Some((1280, 720))));
        assert_eq!(window(""), Ok(None));
        assert!(window("1280").is_err() && window("0x1").is_err());
        assert_eq!(env_lines("A=1\n\n B=x y ").unwrap().len(), 2);
        assert!(env_lines("1A=1").is_err() && env_lines("A").is_err());
        assert!(args_error("-Da='b").is_some());
    }

    #[test]
    fn secrets_are_not_shown() {
        let args = ["run", "--token=secret", "--ram=4G", "--jvm-args=-Da -Db"].map(String::from);
        let line = command_line(&args);
        let quote = if cfg!(windows) { '"' } else { '\'' };
        let expected = format!("rml run --token=•••• --ram=4G --jvm-args={quote}-Da -Db{quote}");
        assert_eq!(line, expected);
    }
}
