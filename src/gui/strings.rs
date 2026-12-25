//! Every word of the interface, in one place.

use crate::shared::size;

pub const APP: &str = "RML";
pub const INTERNAL_ERROR: &str = "Internal error";

#[cfg(target_os = "linux")]
pub const NO_DISPLAY: &str =
    "there is no desktop to open a window on; rml tui needs only a terminal";

pub fn no_window(error: &str) -> String {
    format!("the window could not be opened: {error}")
}

// Navigation
pub const NAV_HOME: &str = "Home";
pub const NAV_LIBRARY: &str = "Library";
pub const NAV_MODRINTH: &str = "Modrinth";
pub const NAV_VERSIONS: &str = "Versions";
pub const NAV_SERVERS: &str = "Servers";
pub const NAV_ACCOUNTS: &str = "Accounts";
pub const NAV_SKINS: &str = "Skins";
pub const NAV_LOGS: &str = "Logs";
pub const NAV_COMMANDS: &str = "Commands";
pub const NAV_CLEAN: &str = "Clean up";
pub const NAV_APPEARANCE: &str = "Appearance";
pub const NAV_SETTINGS: &str = "Settings";

// Common
pub const BACK: &str = "Back";
pub const CANCEL: &str = "Cancel";
pub const CLOSE: &str = "Close";
pub const DISMISS: &str = "Dismiss";
pub const TRY_AGAIN: &str = "Try again";
pub const STOP: &str = "Stop";
pub const PLAY: &str = "Play";

pub fn type_to_confirm(word: &str) -> String {
    format!("Type {word} to confirm")
}

// Preferences
pub fn prefs_broken(path: &str, error: &str) -> String {
    format!("{path} cannot be read, so nothing is saved in it: {error}")
}

pub fn prefs_not_saved(error: &str) -> String {
    format!("The preferences were not saved. {error}")
}

pub fn theme_broken(path: &str) -> String {
    format!("Not a theme: {path}")
}

// Running things
pub const TASKS: &str = "Running now";
pub const TASKS_EMPTY: &str = "Nothing is running";
pub const TASKS_EMPTY_TEXT: &str = "Installs and games you start show up here.";
pub const TASKS_CLEAR: &str = "Clear finished";
pub const TASK_WAITING: &str = "Waiting";
pub const TASK_DONE: &str = "Done";
pub const TASK_STOPPED: &str = "Stopped";
pub const TASK_FAILED: &str = "Failed";
pub const STAGE_ACCOUNT: &str = "Checking the account";
pub const STAGE_RESOLVE: &str = "Reading the version";
pub const STAGE_CLIENT: &str = "Game file";
pub const STAGE_LIBRARIES: &str = "Libraries";
pub const STAGE_NATIVES: &str = "Native files";
pub const STAGE_ASSETS: &str = "Sounds and textures";
pub const STAGE_JAVA: &str = "Java";
pub const STAGE_LOADER_FIND: &str = "Looking for the loader release";

pub fn running(count: usize) -> String {
    format!("{count} running")
}

/// `Libraries · 12 of 80 files · 4.1 MiB of 60 MiB · 2.0 MiB/s`
pub fn progress(
    stage: &str,
    files: Option<(usize, usize)>,
    (done, total): (u64, u64),
    speed: Option<u64>,
) -> String {
    let mut parts = vec![stage.to_string()];
    if let Some((done, total)) = files {
        parts.push(format!("{done} of {total} files"));
    }
    if total > 0 {
        parts.push(format!("{} of {}", size(done), size(total)));
    }
    parts.extend(speed.map(|speed| format!("{}/s", size(speed))));
    parts.retain(|part| !part.is_empty());
    parts.join(" · ")
}

pub fn task_failed(title: &str, error: &str) -> String {
    format!("{title}: {error}")
}

pub fn stop_what(title: &str) -> String {
    format!("Stop {title}?")
}

pub const STOP_GAME: &str = "The game is asked to close. What the world has not saved yet is lost.";
pub const QUIT: &str = "Close RML?";
pub const QUIT_BUTTON: &str = "Stop and close";
pub const QUITTING: &str = "Closing…";
pub const QUITTING_TEXT: &str = "Waiting for what still runs to end.";

pub fn quit_text(names: &[String]) -> String {
    format!(
        "Still running: {}. Closing the window stops games and downloads; changes of files are finished first.",
        names.join(", ")
    )
}

// Games
pub const GAME_RUNNING: &str = "Running";
pub const GAME_PREPARING: &str = "Preparing";
pub const GAME_STOPPING: &str = "Closing";
pub const GAME_ENDED: &str = "Ended";
pub const GAME_FAILED: &str = "Ended with an error";
pub const GAME_LEAVE: &str = "You can leave this page; the game goes on. Closing RML asks first.";
pub const GAME_FAILED_TITLE: &str = "The game ended with an error.";
pub const GAME_REFUSED_TITLE: &str = "The game was not started.";
pub const GAME_AGAIN: &str = "Play again";
pub const GAME_FIND: &str = "Find in the log";
pub const GAME_NO_LOG: &str = "Nothing printed yet";
pub const GAME_NONE: &str = "This game was not started from here";
pub const GAME_NONE_TEXT: &str = "Start it in the library to see its log.";
pub const TO_LIBRARY: &str = "Open the library";

pub fn minecraft(version: &str) -> String {
    format!("Minecraft {version}")
}

pub fn preparing(title: &str) -> String {
    format!("Prepare {title}")
}

pub fn installing_loader(loader: &str, version: &str) -> String {
    format!("{} {version}", loader_name(Some(loader)))
}

pub fn installing_java(major: u32) -> String {
    format!("Java {major}")
}

/// `01:02:03`
pub fn clock(seconds: u64) -> String {
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    format!("{hours:02}:{minutes:02}:{:02}", seconds % 60)
}

// Library
pub const ADD_FOLDER: &str = "Add folder";
pub const IMPORT: &str = "Import";
pub const NEW_INSTANCE: &str = "New instance";
pub const LIBRARY_FIND: &str = "Filter by name or version";
pub const ALL: &str = "All";
pub const GRID: &str = "Grid";
pub const LIST: &str = "List";
pub const RELOAD: &str = "Reload";
pub const SORT_RECENT: &str = "Played lately";
pub const SORT_NAME: &str = "Name";
pub const SORT_TIME: &str = "Time played";
pub const SORT_VERSION: &str = "Version";
pub const INSTANCES: &str = "Instances";
pub const NO_INSTANCE_MATCHES: &str = "No instance matches.";
pub const NOTHING_MATCHES: &str = "Nothing matches.";
pub const CLEAR_FILTER: &str = "Clear the filter";
pub const FOLDERS: &str = "Game folders";
pub const FOUND: &str = "found by itself";
pub const FOLDER_MISSING: &str = "not there";
pub const PLAY_WITH: &str = "Play…";
pub const FORGET_FOLDER: &str = "Remove from the list";
pub const FORGET_TEXT: &str = "The folder and its files stay where they are.";
pub const REMOVE: &str = "Remove";
pub const INSTALLED: &str = "Installed versions";
pub const INSTALLED_TEXT: &str = "These play in ~/.minecraft, without an instance.";
pub const MANAGE_VERSIONS: &str = "Manage versions";
pub const UNREADABLE: &str = "Settings unreadable";
pub const OPEN_FOLDER: &str = "Open folder";
pub const MORE: &str = "More";
pub const DETAILS: &str = "Details";
pub const PLAY_OFFLINE: &str = "Play offline";
pub const PLAY_OPTIONS: &str = "Launch with options…";
pub const SHOW_LOG: &str = "Show the log";
pub const CONTENTS: &str = "Mods, worlds and more";
pub const EDIT_SETTINGS: &str = "Edit settings";
pub const SNAPSHOTS: &str = "Snapshots…";
pub const DELETE: &str = "Delete…";
pub const DELETE_INSTANCE: &str = "Delete instance";
pub const DELETE_TEXT: &str = "Its worlds, mods, screenshots, snapshots and backups are deleted for good, and its menu entry is removed.";
pub const PLAY_HELD: &str = "It is about to be changed or deleted. See the running tasks.";
pub const DELETE_RUNNING: &str = "It is running. End the game before you delete it.";
pub const IS_PACK: &str = " · modpack";
pub const COLUMN_NAME: &str = "Name";
pub const COLUMN_VERSION: &str = "Version";
pub const COLUMN_LOADER: &str = "Loader";
pub const COLUMN_PLAYED: &str = "Last played";
pub const COLUMN_TIME: &str = "Time";
pub const NEVER: &str = "Never played";
pub const NOTHING: &str = "—";
pub const LIBRARY_EMPTY: &str = "No instances yet";
pub const LIBRARY_EMPTY_TEXT: &str = "Make one, bring one from another launcher, or start from a modpack. You can also add a game folder you already have, such as ~/.minecraft.";
pub const FIND_PACKS: &str = "Find modpacks";
pub const LIBRARY_FAILED: &str = "The library could not be read";
pub const OPEN_SETTINGS: &str = "Open Settings";
pub const FOLDER_TITLE: &str = "Add a game folder";
pub const FOLDER: &str = "Folder";
pub const FOLDER_EXAMPLE: &str = "~/games/old-minecraft";
pub const FOLDER_HELP: &str =
    "A folder the game runs in, with its saves and mods. It is only listed; nothing is copied.";
pub const FOLDER_NONE: &str = "Enter the path of a folder.";
pub const FOLDER_RELATIVE: &str = "Enter a full path, starting with / or ~.";
pub const FOLDER_KNOWN: &str = "This folder is already listed.";
pub const OPEN_INSTANCE: &str = "Open instance";

pub fn delete_what(name: &str) -> String {
    format!("Delete {name}?")
}

pub fn deleting(name: &str) -> String {
    format!("Delete {name}")
}

pub fn deleted(name: &str) -> String {
    format!("{name} deleted")
}

pub fn forget_what(name: &str) -> String {
    format!("Remove {name} from the list?")
}

pub fn forgetting(name: &str) -> String {
    format!("Remove {name} from the list")
}

pub fn adding(name: &str) -> String {
    format!("Add {name}")
}

/// The name of a loader by its id; none is the game as it comes.
pub fn loader_name(id: Option<&str>) -> &'static str {
    match id {
        Some("fabric") => "Fabric",
        Some("quilt") => "Quilt",
        Some("neoforge") => "NeoForge",
        _ => "Vanilla",
    }
}

/// `79 h`, `15 min`.
pub fn hours(seconds: u64) -> String {
    match seconds {
        0 => NOTHING.into(),
        1..3600 => format!("{} min", (seconds / 60).max(1)),
        _ => format!("{} h", (seconds + 1800) / 3600),
    }
}

/// How long before `now` something was, both in seconds since 1970.
pub fn ago(now: u64, then: u64) -> String {
    const DAY: u64 = 24 * 3600;
    match now.saturating_sub(then) {
        0..3600 => "Just now".into(),
        s @ 3600..DAY => format!("{} h ago", s / 3600),
        s if s < 2 * DAY => "Yesterday".into(),
        s if s < 7 * DAY => format!("{} days ago", s / DAY),
        s if s < 14 * DAY => "Last week".into(),
        s if s < 60 * DAY => format!("{} weeks ago", s / (7 * DAY)),
        s if s < 730 * DAY => format!("{} months ago", s / (30 * DAY)),
        s => format!("{} years ago", s / (365 * DAY)),
    }
}

// Pages to come
pub const SOON: &str = "This page is not ready yet";
pub const SOON_TEXT: &str =
    "The terminal interface has it already: rml tui. In a shell, rml --help lists all commands.";
pub const LAUNCH: &str = "Launch";
