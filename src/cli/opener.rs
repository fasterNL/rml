//! Handing a file or an address to the program the system has for it.

use std::ffi::OsStr;
use std::process::Command;

/// The command that opens `target`.
pub fn command(target: impl AsRef<OsStr>) -> Command {
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = Command::new("rundll32");
    #[cfg(target_os = "windows")]
    command.arg("url.dll,FileProtocolHandler");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut command = Command::new("xdg-open");
    command.arg(target);
    command
}
