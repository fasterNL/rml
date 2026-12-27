//! The entry of `rml` in the application menu, as the Desktop Entry Specification
//! has it: for Linux and the BSDs.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::{Outcome, error};

/// Marks a file as ours: no other one is replaced or removed.
const MARK: &str = "X-RML-Launcher=true";
const LOGO: &[u8] = include_bytes!("../../assets/gui/logo.svg");

/// Whether this system has such a menu.
pub const SUPPORTED: bool = cfg!(all(
    unix,
    not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    ))
));

fn data_home() -> Outcome<PathBuf> {
    if !SUPPORTED {
        return Err("menu entries are made on Linux and BSD only".into());
    }
    // A relative one is to be ignored
    let set = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    if let Some(path) = set {
        return Ok(path);
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|home| home.join(".local/share"))
        .ok_or_else(|| "neither XDG_DATA_HOME nor HOME is set".into())
}

fn entry_in(data: &Path) -> PathBuf {
    data.join("applications/rml.desktop")
}

fn icon_in(data: &Path) -> PathBuf {
    data.join("icons/hicolor/scalable/apps/rml.svg")
}

fn is_ours(entry: &Path) -> bool {
    std::fs::read_to_string(entry).is_ok_and(|text| text.lines().any(|line| line == MARK))
}

/// The entry, if it is there and was made by `rml`.
// For the window
#[allow(dead_code)]
pub fn installed() -> Option<PathBuf> {
    let entry = entry_in(&data_home().ok()?);
    is_ours(&entry).then_some(entry)
}

/// The path of the program as a value of `Exec`: quoted, with what the quotes do
/// not take escaped, and then escaped again as every string of the file is.
fn exec_word(path: &str) -> Outcome<String> {
    if path.chars().any(|c| c.is_control()) || path.contains('=') {
        return Err(format!(
            "a menu entry cannot start a program at a path with `=` or a line break: {}",
            super::text::clean(path)
        ));
    }
    let mut quoted = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(c);
            }
            // Escaped for the quotes, and both again for the string
            '\\' => quoted.push_str("\\\\\\\\"),
            // Else the start of a field code
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    Ok(quoted)
}

fn entry_text(program: &str, window: bool) -> Outcome<String> {
    let (command, terminal) = match window {
        true => ("gui", false),
        false => ("tui", true),
    };
    let program = exec_word(program)?;
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=RML\nComment=Minecraft launcher\n\
         Exec={program} {command}\nIcon=rml\nTerminal={terminal}\nCategories=Game;\n{MARK}\n"
    ))
}

/// Writes a file that appears complete or not at all.
fn write(path: &Path, bytes: &[u8]) -> Outcome<()> {
    let dir = path.parent().ok_or("no directory")?;
    let failed = |e: std::io::Error| format!("cannot write {}: {}", path.display(), error(e));
    std::fs::create_dir_all(dir).map_err(failed)?;
    let mut builder = tempfile::Builder::new();
    builder.prefix(".rml-tmp-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o644));
    }
    let mut temp = builder.tempfile_in(dir).map_err(failed)?;
    temp.write_all(bytes).map_err(failed)?;
    temp.persist(path).map_err(|e| failed(e.error))?;
    Ok(())
}

/// Makes the entry that starts this executable, with its window if the build has
/// one, else in a terminal. Returns the path of the entry.
pub fn install() -> Outcome<PathBuf> {
    let data = data_home()?;
    if !cfg!(any(feature = "gui", feature = "tui")) {
        return Err("this build has neither `rml gui` nor `rml tui` to start".into());
    }
    let program = std::env::current_exe().map_err(error)?;
    let program = program.to_str().ok_or("the path of rml is not UTF-8")?;
    let text = entry_text(program, cfg!(feature = "gui"))?;
    let entry = entry_in(&data);
    if entry.symlink_metadata().is_ok() && !is_ours(&entry) {
        return Err(format!(
            "{} was not made by rml: it is left as it is",
            entry.display()
        ));
    }
    let icon = icon_in(&data);
    // An icon of someone else stays
    if icon.symlink_metadata().is_err() {
        write(&icon, LOGO)?;
    }
    write(&entry, text.as_bytes())?;
    Ok(entry)
}

/// Removes the entry and its icon, if `rml` made them. `None` if there is none.
pub fn remove() -> Outcome<Option<PathBuf>> {
    let data = data_home()?;
    let entry = entry_in(&data);
    if entry.symlink_metadata().is_err() {
        return Ok(None);
    }
    if !is_ours(&entry) {
        return Err(format!(
            "{} was not made by rml: it is left as it is",
            entry.display()
        ));
    }
    let failed = |e| format!("cannot remove {}: {}", entry.display(), error(e));
    std::fs::remove_file(&entry).map_err(failed)?;
    let icon = icon_in(&data);
    if std::fs::read(&icon).is_ok_and(|bytes| bytes == LOGO) {
        let _ = std::fs::remove_file(icon);
    }
    Ok(Some(entry))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_is_quoted() {
        assert_eq!(
            exec_word("/opt/my apps/rml").unwrap(),
            r#""/opt/my apps/rml""#
        );
        assert_eq!(exec_word(r#"/a"b$c`d"#).unwrap(), r#""/a\\"b\\$c\\`d""#);
        assert_eq!(exec_word(r"/a\b%f").unwrap(), r#""/a\\\\b%%f""#);
        assert!(exec_word("/a=b").is_err());
        assert!(exec_word("/a\nb").is_err());
    }

    #[test]
    fn the_terminal_is_asked_for_without_a_window() {
        let text = entry_text("/bin/rml", false).unwrap();
        assert!(text.contains("Exec=\"/bin/rml\" tui\n"), "{text}");
        assert!(text.contains("Terminal=true\n"), "{text}");
    }
}
