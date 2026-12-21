use std::io::{self, IsTerminal};
/// Never disclose credentials implicitly when redirected.
pub fn confirm(message: &str, no_wait: bool) -> bool {
    if no_wait {
        return true;
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        eprintln!(
            "Credentials hidden. Use --json for machine-readable output or --no-wait to print them."
        );
        return false;
    }
    eprintln!("{}", message.replace("any key", "Enter"));
    let mut input = String::new();
    matches!(io::stdin().read_line(&mut input),Ok(n) if n>0)
}
