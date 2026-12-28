//! Names for every text of the interface. The texts themselves are in
//! `assets/langs/`, see [`super::lang`].

use std::fmt::Display;

use super::lang;

/// A function for each text of a part, which has the same name in the files.
macro_rules! texts {
    ($part:literal; $($(#[$about:meta])* $name:ident),+ $(,)?) => {
        $($(#[$about])* pub fn $name() -> &'static str {
            $crate::gui::lang::text(concat!($part, ".", stringify!($name)))
        })+
    };
}
use texts;
texts! {
    "common";
    app,
    internal_error,
    #[cfg(target_os = "linux")] no_display,
    nav_home,
    drop_replace_text,
    drop_replace,
    nav_library,
    nav_modrinth,
    nav_versions,
    nav_servers,
    nav_accounts,
    nav_skins,
    nav_logs,
    nav_commands,
    nav_clean,
    nav_appearance,
    nav_settings,
    back,
    cancel,
    close,
    dismiss,
    try_again,
    stop,
    play,
    tasks,
    tasks_empty,
    tasks_empty_text,
    tasks_clear,
    task_waiting,
    task_done,
    task_stopped,
    task_failed_word,
    stage_account,
    stage_resolve,
    stage_client,
    stage_libraries,
    stage_natives,
    stage_assets,
    stage_java,
    stage_loader_find,
    stop_game,
    quit,
    quit_button,
    quitting,
    quitting_text,
    game_running,
    game_preparing,
    game_stopping,
    game_ended,
    game_failed,
    game_leave,
    game_failed_title,
    game_refused_title,
    game_again,
    game_find,
    game_no_log,
    game_none,
    game_none_text,
    to_library,
    add_folder,
    import,
    new_instance,
    library_find,
    all,
    grid,
    list,
    reload,
    sort_recent,
    sort_name,
    sort_time,
    sort_version,
    instances,
    no_instance_matches,
    nothing_matches,
    clear_filter,
    folders,
    found,
    folder_missing,
    play_with,
    forget_folder,
    forget_text,
    remove,
    installed,
    installed_text,
    manage_versions,
    unreadable,
    open_folder,
    more,
    details,
    play_offline,
    play_options,
    show_log,
    open_server,
    contents,
    edit_settings,
    snapshots,
    delete,
    delete_instance,
    delete_text,
    play_held,
    delete_running,
    is_pack,
    column_name,
    column_version,
    column_loader,
    column_played,
    column_time,
    never,
    nothing,
    library_empty,
    library_empty_text,
    find_packs,
    library_failed,
    open_settings,
    folder_title,
    folder,
    folder_example,
    folder_help,
    folder_none,
    folder_relative,
    folder_known,
    open_instance,
    launch,
    copy_command,
    copied,
    in_terminal,
    name,
    name_empty,
    window_wrong,
    arrange,
    home_failed,
    home_empty_text,
    all_hidden,
    show_some,
    recently,
    updates,
    check_all,
    checking,
    no_updates,
    review,
    your_servers,
    all_servers,
    no_servers,
    create_one,
    discover,
    browse,
    screenshots,
    no_screenshots,
    loading,
    not_loaded,
    offline_here,
    already_running,
    show_game,
    more_ways,
    modpack,
    state_stopped,
    state_starting,
    state_running,
    state_stopping,
    state_crashed,
    state_orphaned,
    import_instead,
    versions_failed,
    step_version,
    step_name,
    step_options,
    next,
    create_instance,
    version_find,
    snapshot_versions,
    old_versions,
    installed_word,
    no_version_matches,
    only_installed,
    mod_loader,
    no_loader,
    loader_help,
    loader_version,
    latest_build,
    name_help,
    icon,
    on,
    memory,
    memory_default,
    account,
    who_plays,
    no_account,
    microsoft,
    ely,
    ely_about,
    nickname,
    nickname_default,
    backups,
    backups_about,
    backups_wrong,
    memory_wrong,
    advanced_new,
    java_field,
    java_hint,
    window_size,
    jvm_args,
    game_args,
    wrapper,
    environment,
    betafix,
    start_folder,
    start_hint,
    versions_folder,
    assets_folder,
    libs_folder,
    accounts_folder,
    note_installed,
    note_downloads,
    import_from,
    import_path,
    import_example,
    import_help,
    import_read,
    import_no_path,
    reading,
    import_refused,
    kind_pack,
    kind_prism,
    taken,
    not_taken,
    nothing_left_out,
    optional,
    mods_word,
    files_word,
    downloaded,
    skip_command,
    skip_argument,
    skip_java,
    skip_variables,
    skip_link,
    skip_absolute,
    skip_server,
    skip_settings,
    mods_are_programs,
    mods_trust,
    trust,
    import_runs,
    stage_pack,
    what,
    offline_about,
    account_refreshed,
    for_this_launch,
    start_in,
    start_in_about,
    start_menu,
    start_world,
    start_server,
    world_hint,
    world_none,
    server_wrong,
    width,
    height,
    width_and_height,
    sides_wrong,
    advanced,
    as_set,
    off,
    java_and_args,
    loader_and_fixes,
    account_by_hand,
    folders_and_files,
    build_none,
    nickname_word,
    from_account,
    token,
    xuid,
    game_folder_word,
    game_folder_hint,
    start_folder_hint,
    client_jar,
    jar_neoforge,
    jar_forge,
    version_json,
    log_file,
    load_from,
    not_for_instances,
    folder_version,
    version_none,
    without_instance,
    save_settings,
    settings_file,
    save_help,
    save,
    save_title,
    just_command,
    just_title,
    line_wrong,
    nothing_to_play,
    nothing_to_play_text,
    replace,
    replace_text,
    icon_default,
    just_now,
    yesterday,
    last_week,
    friends,
    my_world,
    unit_b,
    unit_kib,
    unit_mib,
    unit_gib,
    unit_tib,
    host_hint,
}

pub fn no_window(error: &str) -> String {
    lang::fill("common.no_window", &[("error", &error)])
}

// Navigation

// Common

pub fn type_to_confirm(word: &str) -> String {
    lang::fill("common.type_to_confirm", &[("word", &word)])
}

// Preferences
pub fn prefs_broken(path: &str, error: &str) -> String {
    lang::fill("common.prefs_broken", &[("path", &path), ("error", &error)])
}

pub fn prefs_not_saved(error: &str) -> String {
    lang::fill("common.prefs_not_saved", &[("error", &error)])
}

pub fn lang_broken(path: &str) -> String {
    lang::fill("common.lang_broken", &[("path", &path)])
}

pub fn theme_broken(path: &str) -> String {
    lang::fill("common.theme_broken", &[("path", &path)])
}

// Running things

pub fn running(count: usize) -> String {
    lang::fill("common.running", &[("count", &count)])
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
        let with: [(&str, &dyn Display); 1] = [("done", &done)];
        parts.push(lang::count("common.progress_files", total as u64, &with));
    }
    if total > 0 {
        let with: [(&str, &dyn Display); 2] = [("done", &size(done)), ("total", &size(total))];
        parts.push(lang::fill("common.progress_bytes", &with));
    }
    let rate = |speed| lang::fill("common.per_second", &[("size", &size(speed))]);
    parts.extend(speed.map(rate));
    parts.retain(|part| !part.is_empty());
    parts.join(" · ")
}

pub fn task_failed(title: &str, error: &str) -> String {
    lang::fill(
        "common.task_failed",
        &[("title", &title), ("error", &error)],
    )
}

pub fn stop_what(title: &str) -> String {
    lang::fill("common.stop_what", &[("title", &title)])
}

pub fn quit_text(names: &[String]) -> String {
    lang::fill("common.quit_text", &[("names", &names.join(", "))])
}

// Games

pub fn minecraft(version: &str) -> String {
    format!("Minecraft {version}")
}

pub fn preparing(title: &str) -> String {
    lang::fill("common.preparing", &[("title", &title)])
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

pub fn delete_what(name: &str) -> String {
    lang::fill("common.delete_what", &[("name", &name)])
}

pub fn deleting(name: &str) -> String {
    lang::fill("common.deleting", &[("name", &name)])
}

pub fn deleted(name: &str) -> String {
    lang::fill("common.deleted", &[("name", &name)])
}

pub fn forget_what(name: &str) -> String {
    lang::fill("common.forget_what", &[("name", &name)])
}

pub fn forgetting(name: &str) -> String {
    lang::fill("common.forgetting", &[("name", &name)])
}

pub fn adding(name: &str) -> String {
    lang::fill("common.adding", &[("name", &name)])
}

/// The name of a loader by its id; none is the game as it comes.
pub fn loader_name(id: Option<&str>) -> &'static str {
    match id {
        Some("fabric") => "Fabric",
        Some("quilt") => "Quilt",
        Some("neoforge") => "NeoForge",
        Some("forge") => "Forge",
        _ => "Vanilla",
    }
}

/// `79 h`, `15 min`.
pub fn hours(seconds: u64) -> String {
    match seconds {
        0 => nothing().into(),
        1..3600 => lang::fill("common.minutes", &[("count", &(seconds / 60).max(1))]),
        _ => lang::fill(
            "common.hours_short",
            &[("count", &((seconds + 1800) / 3600))],
        ),
    }
}

/// How long before `now` something was, both in seconds since 1970.
pub fn ago(now: u64, then: u64) -> String {
    const DAY: u64 = 24 * 3600;
    let of = |key, n| lang::count(key, n, &[]);
    match now.saturating_sub(then) {
        0..3600 => just_now().into(),
        s @ 3600..DAY => of("common.hours_ago", s / 3600).replace("{count}", ""),
        s if s < 2 * DAY => yesterday().into(),
        s if s < 7 * DAY => of("common.days_ago", s / DAY),
        s if s < 14 * DAY => last_week().into(),
        s if s < 60 * DAY => of("common.weeks_ago", s / (7 * DAY)),
        s if s < 730 * DAY => of("common.months_ago", s / (30 * DAY)),
        s => of("common.years_ago", s / (365 * DAY)),
    }
}

// Pages to come

// Forms of new things and launches

pub fn drop_unknown(name: impl Display) -> String {
    lang::fill("common.drop_unknown", &[("name", &name)])
}

pub fn drop_open_first(name: impl Display) -> String {
    lang::fill("common.drop_open_first", &[("name", &name)])
}

pub fn drop_for_server(name: impl Display) -> String {
    lang::fill("common.drop_for_server", &[("name", &name)])
}

pub fn drop_no_packs(name: impl Display) -> String {
    lang::fill("common.drop_no_packs", &[("name", &name)])
}

pub fn drop_needs_file(name: impl Display) -> String {
    lang::fill("common.drop_needs_file", &[("name", &name)])
}

pub fn drop_unclear(name: impl Display) -> String {
    lang::fill("common.drop_unclear", &[("name", &name)])
}

pub fn drop_server_mods(server: impl Display, name: impl Display) -> String {
    lang::fill(
        "common.drop_server_mods",
        &[("server", &server), ("name", &name)],
    )
}

pub fn drop_server_plugins(server: impl Display, name: impl Display) -> String {
    lang::fill(
        "common.drop_server_plugins",
        &[("server", &server), ("name", &name)],
    )
}

pub fn drop_server_neither(server: impl Display, name: impl Display) -> String {
    lang::fill(
        "common.drop_server_neither",
        &[("server", &server), ("name", &name)],
    )
}

pub fn drop_world_running(server: impl Display) -> String {
    lang::fill("common.drop_world_running", &[("server", &server)])
}

pub fn drop_datapack_there(name: impl Display) -> String {
    lang::fill("common.drop_datapack_there", &[("name", &name)])
}

pub fn drop_one_at_a_time(name: impl Display) -> String {
    lang::fill("common.drop_one_at_a_time", &[("name", &name)])
}

pub fn drop_replace_title(name: impl Display) -> String {
    lang::fill("common.drop_replace_title", &[("name", &name)])
}

pub fn drop_adding(name: impl Display) -> String {
    lang::fill("common.drop_adding", &[("name", &name)])
}

pub fn drop_added(name: impl Display) -> String {
    lang::fill("common.drop_added", &[("name", &name)])
}

pub fn drop_added_restart(name: impl Display) -> String {
    lang::fill("common.drop_added_restart", &[("name", &name)])
}

pub fn update_toast(version: impl Display) -> String {
    lang::fill("common.update_toast", &[("version", &version)])
}

pub fn name_refused(reason: &str) -> String {
    lang::fill("common.name_refused", &[("reason", &reason)])
}

pub fn name_taken(name: &str) -> String {
    lang::fill("common.name_taken", &[("name", &name)])
}

pub fn env_wrong(line: &str) -> String {
    lang::fill("common.env_wrong", &[("line", &line)])
}

// Home

pub fn continue_played(when: &str) -> String {
    lang::fill("common.continue_played", &[("when", &when.to_lowercase())])
}

pub fn played_for(hours: &str) -> String {
    lang::fill("common.played_for", &[("hours", &hours)])
}

pub fn open_world(name: &str) -> String {
    lang::fill("common.open_world", &[("name", &name)])
}

pub fn join(name: &str) -> String {
    lang::fill("common.join", &[("name", &name)])
}

pub fn all_of(name: &str) -> String {
    lang::fill("common.all_of", &[("name", &name)])
}

pub fn online(count: usize) -> String {
    lang::fill("common.online", &[("count", &count)])
}

pub fn servers_running(count: usize) -> String {
    lang::fill("common.servers_running", &[("count", &count)])
}

pub fn server_runs(name: &str) -> String {
    lang::fill("common.server_runs", &[("name", &name)])
}

pub fn updates_of(count: usize, file: &str, from: &str, to: &str) -> String {
    lang::count(
        "common.updates_of",
        count as u64,
        &[("file", &file), ("from", &from), ("to", &to)],
    )
}

// New instance

pub fn not_available(version: &str, loaders: &[&str]) -> String {
    lang::fill(
        "common.not_available",
        &[("version", &version), ("loaders", &loaders.join(", "))],
    )
}

pub fn creating(name: &str) -> String {
    lang::fill("common.creating", &[("name", &name)])
}

pub fn created(name: &str) -> String {
    lang::fill("common.created", &[("name", &name)])
}

// Import

pub fn importing(name: &str) -> String {
    lang::fill("common.importing", &[("name", &name)])
}

pub fn imported(name: &str) -> String {
    lang::fill("common.imported", &[("name", &name)])
}

pub fn jar_files(count: usize) -> String {
    lang::fill("common.jar_files", &[("count", &count)])
}

pub fn file_count(count: usize) -> String {
    lang::fill("common.file_count", &[("count", &count)])
}

pub fn checked_files(count: usize) -> String {
    lang::count("common.checked_files", count as u64, &[])
}

// Launch with options

pub fn installed_version(id: &str) -> String {
    lang::fill("common.installed_version", &[("id", &id)])
}

pub fn game_folder(path: &str) -> String {
    lang::fill("common.game_folder", &[("path", &path)])
}

pub fn saved_as(name: &str) -> String {
    lang::fill("common.saved_as", &[("name", &name)])
}

pub fn replace_file(path: &str) -> String {
    lang::fill("common.replace_file", &[("path", &path)])
}

// Icons

pub fn icons_hint(dir: &str) -> String {
    lang::fill("common.icons_hint", &[("dir", &dir)])
}

// The page of an instance

/// A size of a file, with the units of the language.
pub fn size(bytes: u64) -> String {
    size_text(&crate::shared::size(bytes))
}

/// A size that `shared` has written, as `4.1 MiB` or `more than 4.1 MiB`.
pub fn size_text(size: &str) -> String {
    if let Some(rest) = size.strip_prefix("more than ") {
        return lang::fill("common.more_than", &[("size", &size_text(rest))]);
    }
    let Some((number, unit)) = size.rsplit_once(' ') else {
        return size.into();
    };
    let unit = match unit {
        "B" => unit_b(),
        "KiB" => unit_kib(),
        "MiB" => unit_mib(),
        "GiB" => unit_gib(),
        "TiB" => unit_tib(),
        other => other,
    };
    format!("{number} {unit}")
}

/// What `shared` says about things, which is English for the terminal too: the
/// window shows it in its language. What is not known stays as it is.
pub mod shared {
    use crate::gui::lang;
    use std::borrow::Cow;
    use std::fmt::Display;

    super::texts! {
        "shared";
        file,
        size_word,
        loader,
        loaders,
        authors,
        license,
        needs,
        pack,
        saved,
        backups,
        in_use,
        folder,
        taken,
        address,
        hidden,
        playtime,
        last,
        played,
        account,
        memory,
        jvm_args,
        game_args,
        wrapper,
        env,
        window,
        problem,
        unfinished,
        runs_in,
        versions,
        assets,
        libraries,
        accounts,
        game_files,
        installed_in,
        mods,
        packs,
        shaders,
        worlds,
        screenshots,
        crashes,
        settings,
        none,
        yes,
        no,
        on,
        by_default,
        never_played,
        not_listed,
        no_directory,
        offline,
        hour,
        minute,
        second,
        mark_add,
        mark_remove,
        mark_update,
        mark_upgrade,
        mark_problem,
        mark_kept,
        mark_left_out,
        mark_unknown,
        mark_version,
        mark_replaced,
    }
    /// A label of a row.
    pub fn label(known: &str) -> &str {
        match known {
            "File" => file(),
            "Size" => size_word(),
            "Id" => "ID",
            "Loader" => loader(),
            "Loaders" => loaders(),
            "Authors" => authors(),
            "License" => license(),
            "Needs" => needs(),
            "Pack" => pack(),
            "Saved" => saved(),
            "Backups" => backups(),
            "In use" => in_use(),
            "Folder" => folder(),
            "Taken" => taken(),
            "Address" => address(),
            "Hidden" => hidden(),
            "Description" => super::instance::description(),
            "Playtime" => playtime(),
            "Last" => last(),
            "Played" => played(),
            "Account" => account(),
            "Memory" => memory(),
            "JVM args" => jvm_args(),
            "Game args" => game_args(),
            "Wrapper" => wrapper(),
            "Env" => env(),
            "Window" => window(),
            "Problem" => problem(),
            "Unfinished" => unfinished(),
            "Runs in" => runs_in(),
            "Versions" => versions(),
            "Assets" => assets(),
            "Libraries" => libraries(),
            "Accounts" => accounts(),
            "Game files" => game_files(),
            "Installed in" => installed_in(),
            "Mods" => mods(),
            "Packs" => packs(),
            "Shaders" => shaders(),
            "Worlds" => worlds(),
            "Screenshots" => screenshots(),
            "Crashes" => crashes(),
            "Settings" => settings(),
            other => other,
        }
    }
    /// The value of the row with that label. Names, paths and errors are kept.
    pub fn value<'a>(label: &str, value: &'a str) -> Cow<'a, str> {
        let word = |word: &'static str| Cow::Borrowed(word);
        match (label, value) {
            ("Size", _) => super::size_text(value).into(),
            ("Loader", "none") => word(none()),
            ("In use", "yes") => word(yes()),
            ("In use", "no") => word(no()),
            ("Ely.by" | "Betafix", "on") => word(on()),
            ("Memory" | "Java", "default") => word(by_default()),
            ("Playtime", "never played") => word(never_played()),
            ("Playtime", _) => playtime_value(value).map_or(value.into(), Cow::Owned),
            ("Last", _) => duration(value).into(),
            ("Hidden", "not in the game's list") => word(not_listed()),
            ("Problem", "the directory is not there") => word(no_directory()),
            ("Account", _) => account_value(value).into(),
            ("Mods", _) => on_off(value).map_or(value.into(), Cow::Owned),
            ("Worlds", _) => and_more(value).map_or(value.into(), Cow::Owned),
            ("Crashes", _) => crashed(value).map_or(value.into(), Cow::Owned),
            ("Unfinished", _) => waits(value).map_or(value.into(), Cow::Owned),
            ("Backups", _) => kept(value).map_or(value.into(), Cow::Owned),
            _ => value.into(),
        }
    }
    /// `1h 5m`, as `rml instance playtime` writes it.
    pub fn duration(value: &str) -> String {
        let unit = |part: &str| {
            let at = part.len().checked_sub(1)?;
            let (number, unit) = part.split_at_checked(at)?;
            let unit = match unit {
                "h" => hour(),
                "m" => minute(),
                "s" => second(),
                _ => return None,
            };
            number.parse::<u64>().ok()?;
            Some(format!("{number} {unit}"))
        };
        let parts: Option<Vec<String>> = value.split(' ').map(unit).collect();
        parts.map_or_else(|| value.into(), |parts| parts.join(" "))
    }
    fn playtime_value(value: &str) -> Option<String> {
        let (played, launches) = value.strip_suffix(" launches)")?.split_once(" (")?;
        let with: [(&str, &dyn Display); 2] =
            [("played", &duration(played)), ("launches", &launches)];
        Some(lang::fill("shared.playtime_value", &with))
    }
    fn account_value(value: &str) -> String {
        let (value, usual) = match value.strip_suffix(" (default)") {
            Some(value) => (value, true),
            None => (value, false),
        };
        let text = if let Some(name) = value.strip_prefix("saved account ") {
            lang::fill("shared.saved_account", &[("name", &name)])
        } else if let Some(name) = value.strip_prefix("offline, ") {
            lang::fill("shared.offline_name", &[("name", &name)])
        } else if value == "offline" {
            offline().into()
        } else {
            value.into()
        };
        match usual {
            true => lang::fill("shared.usual_account", &[("account", &text)]),
            false => text,
        }
    }
    fn on_off(value: &str) -> Option<String> {
        let (enabled, disabled) = value.strip_suffix(" off")?.split_once(" on, ")?;
        let with: [(&str, &dyn Display); 2] = [("on", &enabled), ("off", &disabled)];
        Some(lang::fill("shared.on_off", &with))
    }
    fn and_more(value: &str) -> Option<String> {
        let (names, more) = value.strip_suffix(" more")?.rsplit_once(" and ")?;
        let more: u64 = more.parse().ok()?;
        let with: [(&str, &dyn Display); 2] = [("names", &names), ("more", &more)];
        Some(lang::fill("shared.and_more", &with))
    }
    fn crashed(value: &str) -> Option<String> {
        let (count, last) = value.split_once(", last ")?;
        let with: [(&str, &dyn Display); 2] = [("count", &count), ("last", &last)];
        Some(lang::fill("shared.crashes_value", &with))
    }
    fn waits(value: &str) -> Option<String> {
        let (count, _) = value.split_once(" for a browser;")?;
        let count = count.parse().ok()?;
        Some(lang::count("shared.unfinished_value", count, &[]))
    }
    fn kept(value: &str) -> Option<String> {
        let keep = value.strip_prefix("worlds before launch, ")?;
        let keep = keep.strip_suffix(" kept")?;
        Some(lang::fill("shared.backups_value", &[("keep", &keep)]))
    }
    /// The line under the name of a world. Other lines are the user's own.
    pub fn about(line: &str) -> Cow<'_, str> {
        let saved = |line: &str| {
            let (count, at) = line.split_once(" backups, saved ")?;
            let count: u64 = count.parse().ok()?;
            Some(lang::count("shared.world_saved", count, &[("time", &at)]))
        };
        let left = |line: &str| {
            let count = line.strip_prefix("only ")?;
            let count = count.strip_suffix(" backups are left; Enter restores one")?;
            Some(lang::count("shared.world_left", count.parse().ok()?, &[]))
        };
        saved(line)
            .or_else(|| left(line))
            .map_or(line.into(), Cow::Owned)
    }
    /// The word before a line of a plan.
    pub fn mark(known: &'static str) -> &'static str {
        match known {
            "add" => mark_add(),
            "remove" => mark_remove(),
            "update" => mark_update(),
            "upgrade" => mark_upgrade(),
            "problem" => mark_problem(),
            "kept" => mark_kept(),
            "left out" => mark_left_out(),
            "unknown" => mark_unknown(),
            "version" => mark_version(),
            "yours, replaced" => mark_replaced(),
            other => other,
        }
    }
}

pub fn not_there(path: &str) -> String {
    lang::fill("common.not_there", &[("path", &path)])
}
pub mod instance {
    use crate::gui::lang;
    use std::fmt::Display;
    super::texts! {
        "instance";
        with_friends,
        with_friends_text,
        server_name,
        make_server,
        import_world,
        import_world_text,
        importing_world,
        pack_update,
        pack_repair,
        pack_whole,
        pack_note,
        tab_overview,
        tab_mods,
        tab_packs,
        tab_shaders,
        tab_worlds,
        tab_servers,
        tab_screenshots,
        tab_snapshots,
        tab_logs,
        tab_settings,
        failed,
        part_failed,
        running,
        more_play,
        play_go,
        copy,
        rename,
        take,
        roll_back,
        export,
        shortcut_add,
        shortcut_desktop,
        shortcut_remove,
        delete,
        crashed,
        see_logs,
        time_played,
        launches,
        last_session,
        last_played,
        jump_back,
        play_world,
        join,
        latest_shot,
        all_shots,
        not_played,
        not_played_text,
        this,
        memory,
        java,
        java_usual,
        account,
        offline_account,
        modpack,
        snapshot,
        none_yet,
        folder,
        edit,
        show_all,
        filter,
        add_file,
        find,
        check,
        checking,
        name,
        version,
        size,
        enabled,
        on,
        off,
        details,
        remove,
        enable,
        disable,
        upgrade,
        nothing_matches,
        no_mods,
        no_packs,
        no_shaders,
        empty_content,
        vanilla,
        vanilla_text,
        choose_loader,
        lock_file,
        lock_text,
        locked_text,
        verify,
        lock,
        lock_again,
        lock_written,
        lock_clean,
        remove_mod_text,
        remove_file_text,
        add_file_title,
        path,
        add_file_help,
        path_none,
        path_relative,
        look_up,
        state,
        disabled,
        channel_release,
        channel_beta,
        channel_alpha,
        allow,
        up_to_date,
        upgrade_note,
        blocked,
        close,
        no_worlds,
        no_worlds_text,
        not_backed,
        change,
        back_up_all,
        back_up,
        keep,
        keep_help,
        keep_wrong,
        force_backup,
        force_restore,
        no_backups,
        deleted_world,
        backups,
        hide_backups,
        restore,
        restore_go,
        replace,
        as_copy,
        restore_note,
        world_name,
        name_taken,
        no_servers,
        no_servers_text,
        servers_text,
        add_server,
        add_server_title,
        address,
        address_help,
        name_none,
        address_wrong,
        remove_server_text,
        no_shots,
        no_shots_text,
        open_newest,
        open_viewer,
        delete_shot,
        delete_shot_title,
        delete_word,
        show_more_word,
        no_snapshots,
        no_snapshots_text,
        snapshots_text,
        take_title,
        take_go,
        message,
        message_example,
        message_help,
        manual,
        auto,
        no_message,
        roll_go,
        roll_note,
        delete_snapshot_word,
        unfinished,
        unfinished_text,
        recover,
        nothing_snapshot,
        no_log,
        no_log_text,
        log_file,
        all_logs,
        copy_title,
        copy_name,
        copy_help,
        copy_go,
        rename_title,
        new_name,
        rename_help,
        rename_go,
        export_title,
        export_file,
        pack_version,
        include,
        include_help,
        export_note,
        export_go,
        file_exists,
        file_relative,
        delete_text,
        show_title,
        text,
        json,
        copy_clipboard,
        copy_command,
        general,
        game,
        advanced,
        show_text,
        default,
        save,
        discard,
        only_changed,
        saved,
        unreadable_settings,
        bad_window,
        bad_version,
        bad_backup,
        no_loader,
        only_regular,
        shortcut_added,
        shortcut_none,
        shortcut_removed,
        looking_up,
        include_servers,
        description,
        about_row,
        set_icon,
        set_icon_help,
        set_icon_usual,
        set_version,
        set_version_help,
        set_loader,
        set_loader_help,
        set_loader_usual,
        set_loader_version,
        set_loader_version_help,
        set_ram,
        set_ram_help,
        set_profile,
        set_profile_help,
        set_profile_usual,
        set_username,
        set_username_help,
        set_ely_help,
        set_ely_usual,
        set_window,
        set_window_help,
        set_window_usual,
        set_backup,
        set_backup_help,
        set_backup_usual,
        set_java_help,
        set_java_usual,
        set_jvm,
        set_jvm_help,
        set_jvm_usual,
        set_game,
        set_game_help,
        set_game_usual,
        set_wrapper,
        set_wrapper_help,
        set_wrapper_usual,
        set_env,
        set_env_help,
        set_env_usual,
        set_betafix,
        set_betafix_help,
        set_betafix_usual,
        set_spawn,
        set_spawn_help,
        set_spawn_usual,
        set_versions,
        set_versions_help,
        set_versions_usual,
        set_assets,
        set_assets_help,
        set_assets_usual,
        set_libs,
        set_libs_help,
        set_libs_usual,
        set_auth,
        set_auth_help,
        set_auth_usual,
        set_loader_version_usual,
    }
    pub fn newer(version: &str) -> String {
        lang::fill("instance.newer", &[("version", &version)])
    }

    pub fn pack_later(version: &str, minecraft: &str) -> String {
        lang::fill(
            "instance.pack_later",
            &[("version", &version), ("minecraft", &minecraft)],
        )
    }

    pub fn pack_downloading(done: usize, total: usize) -> String {
        lang::fill(
            "instance.pack_downloading",
            &[("done", &done), ("total", &total)],
        )
    }

    pub fn pack_backup(percent: u64) -> String {
        lang::fill("instance.pack_backup", &[("percent", &percent)])
    }

    pub fn pack_done(updated: usize, added: usize, removed: usize) -> String {
        lang::fill(
            "instance.pack_done",
            &[
                ("updated", &updated),
                ("added", &added),
                ("removed", &removed),
            ],
        )
    }

    pub fn pack_more(count: usize) -> String {
        lang::count("instance.pack_more", count as u64, &[])
    }

    pub fn remove_what(name: &str) -> String {
        lang::fill("instance.remove_what", &[("name", &name)])
    }
    pub fn remove_many(count: usize) -> String {
        lang::count("instance.remove_many", count as u64, &[])
    }
    pub fn selected(count: usize) -> String {
        lang::fill("instance.selected", &[("count", &count)])
    }
    pub fn show_more(left: usize) -> String {
        lang::fill(
            "instance.show_more",
            &[("word", &show_more_word()), ("left", &left)],
        )
    }
    pub fn upgrade_count(count: usize) -> String {
        lang::count("instance.upgrade_count", count as u64, &[])
    }
    pub fn lock_report(missing: usize, changed: usize, extra: usize) -> String {
        lang::fill(
            "instance.lock_report",
            &[
                ("missing", &missing),
                ("changed", &changed),
                ("extra", &extra),
            ],
        )
    }
    pub fn pictures(count: usize) -> String {
        lang::count("instance.pictures", count as u64, &[])
    }
    pub fn kept(keep: u32) -> String {
        lang::fill("instance.kept", &[("keep", &keep)])
    }
    pub fn backup_count(count: usize) -> String {
        match count {
            0 => no_backups().into(),
            _ => lang::count("instance.backups_counted", count as u64, &[]),
        }
    }
    pub fn roll_title(id: u64) -> String {
        lang::fill("instance.roll_title", &[("id", &id)])
    }
    pub fn delete_snapshot(id: u64) -> String {
        lang::fill("instance.delete_snapshot", &[("id", &id)])
    }
    pub fn delete_snapshot_text(message: &str) -> String {
        lang::fill("instance.delete_snapshot_text", &[("message", &message)])
    }
    pub fn files(count: usize) -> String {
        lang::count("instance.files", count as u64, &[])
    }
    pub fn exported(file: &str, linked: usize, stored: usize, skipped: &[String]) -> String {
        let with: [(&str, &dyn Display); 3] =
            [("file", &file), ("linked", &linked), ("stored", &stored)];
        let mut text = lang::fill("instance.exported_done", &with);
        if !skipped.is_empty() {
            let mut names = skipped
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            if skipped.len() > 5 {
                names.push('…');
            }
            let count = skipped.len();
            let with: [(&str, &dyn Display); 3] =
                [("text", &text), ("count", &count), ("names", &names)];
            text = lang::fill("instance.exported_skipped", &with);
        }
        text
    }
    pub fn default_is(value: &str) -> String {
        lang::fill("instance.default_is", &[("value", &value)])
    }
    pub fn copy_of(name: &str) -> String {
        lang::fill("instance.copy_of", &[("name", &name)])
    }
    pub fn backed_up_one(name: &str) -> String {
        lang::fill("instance.backed_up_one", &[("name", &name)])
    }
    pub fn backed_up_many(count: usize) -> String {
        lang::count("instance.backed_up_many", count as u64, &[])
    }
    pub fn restored_world(world: &str, backup: &str) -> String {
        lang::fill(
            "instance.restored_world",
            &[("world", &world), ("backup", &backup)],
        )
    }
    pub fn world_restored(world: &str) -> String {
        lang::fill("instance.world_restored", &[("world", &world)])
    }
    pub fn added(name: &str) -> String {
        lang::fill("instance.added", &[("name", &name)])
    }
    pub fn backup_of(name: &str, size: &str) -> String {
        lang::fill("instance.backup_of", &[("name", &name), ("size", &size)])
    }
    pub fn removed_files(count: usize) -> String {
        lang::count("instance.removed_files", count as u64, &[])
    }
    pub fn upgraded(upgraded: usize, added: usize) -> String {
        lang::fill(
            "instance.upgraded",
            &[("upgraded", &upgraded), ("added", &added)],
        )
    }
    pub fn required_by(line: &str, name: &str) -> String {
        lang::fill("instance.required_by", &[("line", &line), ("name", &name)])
    }
    pub fn left_alone(file: &str) -> String {
        lang::fill("instance.left_alone", &[("file", &file)])
    }
    pub fn up_to_date_count(count: usize) -> String {
        lang::fill("instance.up_to_date_count", &[("count", &count)])
    }
    pub fn renamed_to(name: &str) -> String {
        lang::fill("instance.renamed_to", &[("name", &name)])
    }
    pub fn menu_entry_old(text: &str, error: &str) -> String {
        lang::fill(
            "instance.menu_entry_old",
            &[("text", &text), ("error", &error)],
        )
    }
    pub fn copied_to(name: &str) -> String {
        lang::fill("instance.copied_to", &[("name", &name)])
    }
    pub fn snapshot_saved(id: u64) -> String {
        lang::fill("instance.snapshot_saved", &[("id", &id)])
    }
    pub fn snapshot_restored(id: u64, before: u64) -> String {
        lang::fill(
            "instance.snapshot_restored",
            &[("id", &id), ("before", &before)],
        )
    }
    pub fn snapshot_same(id: u64) -> String {
        lang::fill("instance.snapshot_same", &[("id", &id)])
    }
    pub fn snapshot_deleted(id: u64) -> String {
        lang::fill("instance.snapshot_deleted", &[("id", &id)])
    }
    pub fn and_more(count: usize) -> String {
        lang::fill("instance.and_more", &[("count", &count)])
    }
    pub fn world_line(size: &str) -> String {
        lang::fill("instance.world_line", &[("size", &size)])
    }
    pub fn server_line(address: &str) -> String {
        lang::fill("instance.server_line", &[("address", &address)])
    }
    pub fn icon_kept(text: &str, error: &str) -> String {
        lang::fill("instance.icon_kept", &[("text", &text), ("error", &error)])
    }
    pub fn made_launch(size: &str) -> String {
        lang::fill("instance.made_launch", &[("size", &size)])
    }
    pub fn made_restore(size: &str) -> String {
        lang::fill("instance.made_restore", &[("size", &size)])
    }
    pub fn made_update(size: &str) -> String {
        lang::fill("instance.made_update", &[("size", &size)])
    }
    pub fn made_hand(size: &str) -> String {
        lang::fill("instance.made_hand", &[("size", &size)])
    }

    pub fn with_friends_title(world: impl Display) -> String {
        lang::fill("instance.with_friends_title", &[("world", &world)])
    }

    pub fn left_out(names: impl Display) -> String {
        lang::fill("instance.left_out", &[("names", &names)])
    }

    pub fn unchecked_mods(names: impl Display) -> String {
        lang::fill("instance.unchecked_mods", &[("names", &names)])
    }

    pub fn names_more(names: impl Display, more: impl Display) -> String {
        lang::fill("instance.names_more", &[("names", &names), ("more", &more)])
    }

    pub fn world_imported(name: impl Display) -> String {
        lang::fill("instance.world_imported", &[("name", &name)])
    }
}

// Modrinth, a project and the versions

pub mod catalog {
    use crate::gui::lang;
    super::texts! {
        "catalog";
        update_to,
        other_versions,
        replaces,
        search,
        into,
        no_target,
        find_target,
        instance,
        server,
        folder,
        game_version,
        add_version,
        loader,
        category,
        client_side,
        server_side,
        per_page,
        drop_filters,
        fit,
        quilt_note,
        installed,
        install,
        by_name,
        by_name_label,
        by_name_help,
        several_where,
        several_show,
        show,
        copy_json,
        copy_command,
        copied,
        import_pack,
        previous,
        next,
        nothing,
        nothing_text,
        no_answer,
        about,
        versions,
        dependencies,
        team,
        downloads_word,
        followers,
        license,
        updated,
        links,
        page,
        source,
        issues,
        wiki,
        discord,
        copy_link,
        all_channels,
        all_versions,
        all_loaders,
        only_fits,
        fits,
        no_fit,
        copy_id,
        no_versions,
        no_versions_text,
        no_dependencies,
        all_optional,
        install_together,
        not_on_modrinth,
        loading,
        planning,
        new_instance_pack,
        snapshot_note,
        nothing_to_do,
        exists,
        replace,
        allow_problems,
        world,
        no_world,
        download_to,
        world_note,
        running,
        no_file,
        picture,
        types_all,
        types_mods,
        types_modpacks,
        types_resource_packs,
        types_shaders,
        types_data_packs,
        types_plugins,
        types_worlds,
        sorts_relevance,
        sorts_downloads,
        sorts_follows,
        sorts_newest,
        sorts_updated,
        sorts_popularity,
        sorts_rating,
        sorts_name,
        sorts_author,
        sides_any,
        sides_required,
        sides_optional,
        files_row,
    }
    pub fn types() -> [&'static str; 8] {
        [
            types_all(),
            types_mods(),
            types_modpacks(),
            types_resource_packs(),
            types_shaders(),
            types_data_packs(),
            types_plugins(),
            types_worlds(),
        ]
    }
    pub fn sort_by(name: &str) -> &'static str {
        match name {
            "downloads" => sorts_downloads(),
            "follows" => sorts_follows(),
            "newest" => sorts_newest(),
            "updated" => sorts_updated(),
            "popularity" => sorts_popularity(),
            "rating" => sorts_rating(),
            "name" => sorts_name(),
            "author" => sorts_author(),
            _ => sorts_relevance(),
        }
    }
    pub fn sides() -> [&'static str; 3] {
        [sides_any(), sides_required(), sides_optional()]
    }

    pub fn installing_several(count: usize, into: &str) -> String {
        lang::count(
            "catalog.installing_several",
            count as u64,
            &[("into", &into)],
        )
    }

    pub fn installed_several(count: usize, into: &str) -> String {
        lang::count(
            "catalog.installed_several",
            count as u64,
            &[("into", &into)],
        )
    }

    pub fn page_of(page: u32, pages: u64) -> String {
        lang::fill("catalog.page_of", &[("page", &page), ("pages", &pages)])
    }
    pub fn found(count: u64) -> String {
        lang::count("catalog.found", count, &[])
    }
    pub fn downloads(count: u64) -> String {
        let short = |key, value: f64| lang::fill(key, &[("value", &format!("{value:.1}"))]);
        match count {
            0..1000 => lang::count("catalog.downloads_few", count, &[]),
            1000..1_000_000 => short("catalog.downloads_thousands", count as f64 / 1e3),
            _ => short("catalog.downloads_millions", count as f64 / 1e6),
        }
    }
    pub fn installing(name: &str) -> String {
        lang::fill("catalog.installing", &[("name", &name)])
    }
    pub fn installed_into(name: &str, into: &str) -> String {
        lang::fill(
            "catalog.installed_into",
            &[("name", &name), ("into", &into)],
        )
    }
    pub fn made_instance(name: &str) -> String {
        lang::fill("catalog.made_instance", &[("name", &name)])
    }
    pub fn cannot_go(kind: &str) -> String {
        lang::fill("catalog.cannot_go", &[("kind", &kind)])
    }
}

pub mod curseforge {
    use crate::gui::lang;
    super::texts! {
        "curseforge";
        search,
        no_answer,
        no_key,
        no_key_text,
        get_key,
        by_name,
        by_name_label,
        by_name_help,
        several_where,
        loader_note,
        likes,
        page,
        not_there,
        browser_help,
        open_page,
        look,
        pack_blocked,
        pack_newer,
        nothing_without,
        unfinished,
        finish,
        lacks_text,
        key_for_rest,
        kind_pack,
    }
    pub fn browser_files(count: usize) -> String {
        lang::count("curseforge.browser_files", count as u64, &[])
    }
    pub fn looks_into(folder: &str) -> String {
        lang::fill("curseforge.looks_into", &[("folder", &folder)])
    }
    pub fn not_downloaded(folder: &str) -> String {
        lang::fill("curseforge.not_downloaded", &[("folder", &folder)])
    }
    pub fn only_browser(file: &str) -> String {
        lang::fill("curseforge.only_browser", &[("file", &file)])
    }
    pub fn no_site(error: &str) -> String {
        lang::fill("curseforge.no_site", &[("error", &error)])
    }
    pub fn installed_without(count: usize, name: &str, into: &str) -> String {
        lang::count(
            "curseforge.installed_without",
            count as u64,
            &[("name", &name), ("into", &into)],
        )
    }
    pub fn installed_rest(name: &str, into: &str) -> String {
        lang::fill(
            "curseforge.installed_rest",
            &[("name", &name), ("into", &into)],
        )
    }
    pub fn made_unfinished(count: usize, name: &str) -> String {
        lang::count(
            "curseforge.made_unfinished",
            count as u64,
            &[("name", &name)],
        )
    }
    pub fn lacks(count: usize) -> String {
        lang::count("curseforge.lacks", count as u64, &[])
    }
    pub fn played_unfinished(count: usize, name: &str) -> String {
        lang::count(
            "curseforge.played_unfinished",
            count as u64,
            &[("name", &name)],
        )
    }
}

// Versions

pub mod versions {
    use crate::gui::lang;
    super::texts! {
        "versions";
        find,
        reload,
        copy_json,
        copied,
        free_space,
        from_json,
        type_word,
        released,
        changed,
        address,
        java_word,
        loaders,
        used_by_word,
        installed_word,
        install,
        new_instance,
        verify,
        repair,
        remove,
        choose,
        nothing,
        no_list,
        show_more,
        client,
        libraries,
        assets,
        soft,
        json_path,
        json_help,
        not_absolute,
        stable,
        core,
        core_note,
        no_builds,
        loading,
        runtimes,
        needs,
        managed,
        system,
        install_java,
        by_number,
        by_version,
        provider,
        component,
        no_java,
        no_java_text,
        fine,
        running,
        java_running,
        remove_text,
        remove_java_text,
        tabs_minecraft,
        tabs_mod_loaders,
        tabs_java,
        kinds_releases,
        kinds_snapshots,
        kinds_old_beta,
        kinds_old_alpha,
        kinds_installed,
        kinds_all,
        providers_mojang,
        providers_adoptium_eclipse_temurin,
        providers_openjdk,
    }
    pub fn tabs() -> [&'static str; 3] {
        [tabs_minecraft(), tabs_mod_loaders(), tabs_java()]
    }
    pub fn kinds() -> [&'static str; 6] {
        [
            kinds_releases(),
            kinds_snapshots(),
            kinds_old_beta(),
            kinds_old_alpha(),
            kinds_installed(),
            kinds_all(),
        ]
    }
    pub fn providers() -> [&'static str; 3] {
        [
            providers_mojang(),
            providers_adoptium_eclipse_temurin(),
            providers_openjdk(),
        ]
    }

    pub fn java(major: u32) -> String {
        format!("Java {major}")
    }
    pub fn remove_what(name: &str) -> String {
        lang::fill("versions.remove_what", &[("name", &name)])
    }
    pub fn used_by(names: &str) -> String {
        lang::fill("versions.used_by", &[("names", &names)])
    }
    pub fn installing(name: &str) -> String {
        lang::fill("versions.installing", &[("name", &name)])
    }
    pub fn installed(name: &str) -> String {
        lang::fill("versions.installed", &[("name", &name)])
    }
    pub fn checking(name: &str) -> String {
        lang::fill("versions.checking", &[("name", &name)])
    }
    pub fn removing(name: &str) -> String {
        lang::fill("versions.removing", &[("name", &name)])
    }
    pub fn removed(name: &str) -> String {
        lang::fill("versions.removed", &[("name", &name)])
    }
    pub fn damaged(missing: usize, corrupt: usize, repaired: bool) -> String {
        let key = if repaired {
            "versions.damaged_repaired"
        } else {
            "versions.damaged_files"
        };
        lang::fill(key, &[("missing", &missing), ("corrupt", &corrupt)])
    }
    pub fn no_support(loader: &str) -> String {
        lang::fill("versions.no_support", &[("loader", &loader)])
    }
    pub fn no_support_for(loader: &str, game: &str, build: &str) -> String {
        lang::fill(
            "versions.no_support_for",
            &[("loader", &loader), ("game", &game), ("build", &build)],
        )
    }
    pub fn no_mojang_java(major: u32) -> String {
        lang::fill("versions.no_mojang_java", &[("major", &major)])
    }
    pub fn loader_for(loader: &str, build: &str, game: &str) -> String {
        lang::fill(
            "versions.loader_for",
            &[("loader", &loader), ("build", &build), ("game", &game)],
        )
    }
}

// Accounts
pub mod accounts {
    use crate::gui::lang;
    use std::fmt::Display;
    super::texts! {
        "accounts";
        subtitle,
        add,
        microsoft,
        ely,
        ely_browser,
        offline,
        game,
        no_default,
        default,
        none,
        none_text,
        sign_ms,
        use_offline,
        failed,
        uuid,
        license,
        owns,
        not_owns,
        not_checked,
        session,
        session_renews,
        session_ends,
        name_only,
        used_by,
        no_instance,
        set_default,
        clear_default,
        renew,
        use_word,
        delete,
        delete_button,
        open_browser,
        copy_code,
        copy_address,
        asking,
        waiting,
        enter_code,
        signing_in,
        sign_in,
        login,
        password,
        two_factor,
        needs_code,
        needs_both,
        no_license,
        bad_address,
        name,
        name_help,
        add_button,
        instance,
        use_button,
        no_instances,
        choose_instance,
        site,
        site_account,
        no_site,
        no_sites,
        current,
        make_current,
        open_skins,
        site_about,
        site_none,
        site_variable,
        site_loading,
        from_browser,
        by_key,
        forget,
        key,
        key_help,
        key_step_open,
        key_step_tools,
        key_step_copy,
        key_step_paste,
        key_secret,
        open_site,
        save,
        browser_title,
        browser_text,
        browser_button,
        forget_title,
        site_saved,
        site_hint,
        site_connected,
        site_not_connected,
        site_forgotten,
        advanced,
        machine,
        machine_about,
        machine_saved,
        machine_none,
        machine_refresh,
        machine_data,
        machine_logout,
        logout_title,
        logout_text,
        logout_button,
        logged_out,
        refreshed,
        patch,
        patch_about,
        patching,
        patched,
        not_used,
        delete_offline_text,
    }

    pub fn browser_failed(error: String) -> String {
        lang::fill("accounts.browser_failed", &[("error", &error)])
    }
    pub fn forget_site(name: &str) -> String {
        lang::fill("accounts.forget_site", &[("name", &name)])
    }

    pub fn instances(count: usize) -> String {
        match count {
            0 => not_used().into(),
            n => lang::count("accounts.instances_counted", n as u64, &[]),
        }
    }
    pub fn delete_title(provider: &str, name: &str) -> String {
        let with: [(&str, &dyn Display); 2] = [("provider", &provider), ("name", &name)];
        match provider {
            "offline" => lang::fill("accounts.delete_offline_title", &with[1..]),
            _ => lang::fill("accounts.delete_account_title", &with),
        }
    }
    pub fn delete_text(provider: &str, instances: &str) -> String {
        let text = match provider {
            "offline" => delete_offline_text().into(),
            _ => lang::fill("accounts.delete_account_text", &[("provider", &provider)]),
        };
        match instances {
            "" => text,
            _ => {
                let with: [(&str, &dyn Display); 2] = [("text", &text), ("instances", &instances)];
                lang::fill("accounts.delete_named_by", &with)
            }
        }
    }
    pub fn deleted(name: &str) -> String {
        lang::fill("accounts.deleted", &[("name", &name)])
    }
    pub fn deleting(name: &str) -> String {
        lang::fill("accounts.deleting", &[("name", &name)])
    }
    pub fn signed_in(name: &str) -> String {
        lang::fill("accounts.signed_in", &[("name", &name)])
    }
    pub fn sign_in_again(name: &str) -> String {
        lang::fill("accounts.sign_in_again", &[("name", &name)])
    }
    pub fn renewed(name: &str) -> String {
        lang::fill("accounts.renewed", &[("name", &name)])
    }
    pub fn now_default(name: &str) -> String {
        lang::fill("accounts.now_default", &[("name", &name)])
    }
    pub fn now_used(instance: &str, name: &str) -> String {
        lang::fill(
            "accounts.now_used",
            &[("instance", &instance), ("name", &name)],
        )
    }
    pub fn worn(id: u64) -> String {
        lang::fill("accounts.worn", &[("id", &id)])
    }
}

/// How a saved account of the skin site is called.
pub fn site_name(name: &str) -> String {
    if rmlib::extra::ely::skins::is_unnamed_site(name) {
        let text = lang::fill("common.unnamed_site", &[("name", &name)]);
        text.trim_end().into()
    } else {
        crate::shared::text::sanitize(name)
    }
}

// Skins
pub mod skins {
    use crate::gui::lang;
    use std::fmt::Display;
    super::texts! {
        "skins";
        color_blue,
        color_green,
        color_orange,
        color_purple,
        color_red,
        color_teal,
        color_grey,
        account,
        worn_now,
        drag,
        subtitle,
        upload,
        catalogue,
        mine,
        wardrobe,
        worn,
        signed_out,
        signed_out_text,
        accounts,
        tag,
        uploader,
        any_kind,
        any_model,
        any_color,
        classic,
        slim,
        old,
        best,
        newest,
        sensitive,
        clear,
        none,
        none_text,
        failed,
        needs_login,
        previous,
        next,
        no_name_search,
        choose,
        outer,
        model,
        kind,
        worn_by,
        views,
        tags,
        name,
        description,
        by,
        wear,
        take_off,
        download,
        edit,
        delete,
        delete_button,
        delete_text,
        take_off_title,
        take_off_text,
        wear_text,
        file,
        file_help,
        check,
        upload_button,
        save_as,
        save,
        convert,
        overwrite_title,
        replace,
        uploading,
        not_yours,
        edited,
        edit_title,
        tags_help,
        no_skin,
        changing_skin,
    }
    pub fn colors() -> [(&'static str, &'static str); 7] {
        [
            (color_blue(), "3b6fd4"),
            (color_green(), "3f9a4a"),
            (color_orange(), "d98a2b"),
            (color_purple(), "8a52c4"),
            (color_red(), "c24040"),
            (color_teal(), "2f9d8f"),
            (color_grey(), "808080"),
        ]
    }

    pub fn wear_title(id: u64) -> String {
        lang::fill("skins.wear_title", &[("id", &id)])
    }
    pub fn delete_title(id: u64) -> String {
        lang::fill("skins.delete_title", &[("id", &id)])
    }
    pub fn changed(previous: Option<u64>, now: Option<u64>) -> String {
        let name = |id: Option<u64>| id.map_or(no_skin().into(), |id: u64| id.to_string());
        let with: [(&str, &dyn Display); 2] = [("from", &name(previous)), ("to", &name(now))];
        lang::fill("skins.changed_from", &with)
    }
    pub fn changing() -> &'static str {
        changing_skin()
    }
    pub fn deleted(id: u64) -> String {
        lang::fill("skins.deleted", &[("id", &id)])
    }
    pub fn uploaded(id: u64) -> String {
        lang::fill("skins.uploaded", &[("id", &id)])
    }
    pub fn saved(path: &str) -> String {
        lang::fill("skins.saved", &[("path", &path)])
    }
    pub fn exists(path: &str) -> String {
        lang::fill("skins.exists", &[("path", &path)])
    }
    pub fn checked(width: u32, height: u32, bytes: usize) -> String {
        let odd = (width, height) != (64, 64) && (width, height) != (64, 32);
        let key = if odd {
            "skins.checked_odd"
        } else {
            "skins.checked_size"
        };
        let size = super::size(bytes as u64);
        lang::fill(
            key,
            &[("width", &width), ("height", &height), ("size", &size)],
        )
    }
    pub fn page(page: u32, pages: u32) -> String {
        lang::fill("skins.page", &[("page", &page), ("pages", &pages)])
    }
}

// Logs
pub mod logs {
    use crate::gui::lang;
    super::texts! {
        "logs";
        subtitle,
        analysis,
        launcher,
        game,
        report,
        search,
        no_match,
        previous,
        next,
        follow,
        reload,
        analyse_file,
        copy,
        open_folder,
        none,
        none_text,
        never,
        failed,
        unknown,
        unknown_text,
        hints,
        suspects,
        evidence,
        mods,
        fix,
        read,
        file,
        file_help,
        analyse,
    }

    pub fn matched(at: usize, total: usize) -> String {
        lang::fill("logs.matched", &[("at", &at), ("total", &total)])
    }
    pub fn confidence(word: &str) -> String {
        lang::fill("logs.confidence", &[("word", &word)])
    }
}

// Clean up
pub mod clean {
    use crate::gui::lang;
    super::texts! {
        "clean";
        kept_custom,
        kept_custom_why,
        kept_java,
        kept_java_why,
        kept_own,
        kept_own_why,
        subtitle,
        copy_json,
        again,
        busy,
        busy_text,
        can_be_freed,
        preview,
        would,
        kept,
        left,
        nothing,
        nothing_text,
        failed,
        cleaning,
        failed_items,
        button,
        category_versions,
        category_loader_profiles,
        category_libraries,
        category_natives,
        category_assets,
        category_java,
        category_unfinished,
    }
    pub fn kept_rows() -> [(&'static str, &'static str); 3] {
        [
            (kept_custom(), kept_custom_why()),
            (kept_java(), kept_java_why()),
            (kept_own(), kept_own_why()),
        ]
    }

    pub fn category(id: &str) -> &'static str {
        match id {
            "versions" => category_versions(),
            "loader_profiles" => category_loader_profiles(),
            "libraries" => category_libraries(),
            "natives" => category_natives(),
            "assets" => category_assets(),
            "java" => category_java(),
            _ => category_unfinished(),
        }
    }
    pub fn also_versions(size: &str) -> String {
        lang::fill("clean.also_versions", &[("size", &size)])
    }
    pub fn items(count: usize) -> String {
        lang::count("clean.items", count as u64, &[])
    }
    pub fn more(count: usize) -> String {
        lang::fill("clean.more", &[("count", &count)])
    }
    pub fn remove(size: &str) -> String {
        lang::fill("clean.remove", &[("size", &size)])
    }
    pub fn title(size: &str) -> String {
        lang::fill("clean.title", &[("size", &size)])
    }
    pub fn text(count: usize, list: &str) -> String {
        lang::fill("clean.text", &[("count", &count), ("list", &list)])
    }
    pub fn freed(size: &str, count: usize) -> String {
        lang::fill("clean.freed", &[("size", &size), ("count", &count)])
    }
    pub fn failures(count: usize) -> String {
        lang::fill("clean.failures", &[("count", &count)])
    }
}

// First run
pub mod welcome {
    use crate::gui::lang;
    super::texts! {
        "welcome";
        title,
        about,
        skip_all,
        folders,
        folders_about,
        root,
        root_help,
        root_wrong,
        check,
        writable,
        not_writable,
        no_java,
        account,
        account_about,
        microsoft,
        name,
        name_help,
        look,
        look_about,
        dark,
        light,
        system,
        instance,
        instance_about,
        instance_name,
        version,
        loader,
        vanilla,
        no_versions,
        loading,
        back,
        skip,
        next,
        finish,
        skip_finish,
        setting_up,
        completions_about,
        completions,
        steps_folders,
        steps_account,
        steps_look,
        steps_first_instance,
    }
    pub fn steps() -> [&'static str; 4] {
        [
            steps_folders(),
            steps_account(),
            steps_look(),
            steps_first_instance(),
        ]
    }

    pub fn java(found: &str) -> String {
        lang::fill("welcome.java", &[("found", &found)])
    }
}

// Your own servers
pub mod hosting {
    use crate::gui::lang;
    use std::fmt::Display;
    super::texts! {
        "hosting";
        rename,
        copy_server,
        import_world,
        stop_first,
        new_name,
        copy_help,
        rename_help,
        rename_go,
        copy_go,
        import_text,
        import_path,
        choose_folder,
        import_go,
        no_such_path,
        newer_title,
        newer_text,
        newer_anyway,
        newer_failed,
        backup_every,
        backup_every_help,
        backup_every_folia,
        backup_every_keep,
        backup_every_keep_help,
        backup_every_wrong,
        backup_every_keep_wrong,
        care,
        friends,
        friends_here,
        friends_home,
        friends_closed,
        friends_open,
        friends_firewall,
        friends_far,
        friends_vpn,
        friends_accounts,
        check_accounts,
        back_up_world,
        quick,
        quick_list,
        quick_save,
        quick_say,
        quick_day,
        quick_clear,
        quick_reload,
        quick_help,
        new,
        filter,
        yours,
        joined,
        joined_text,
        goes_on,
        none,
        none_text,
        unreadable,
        one_unreadable,
        hidden_entry,
        start,
        start_again,
        restart,
        kill,
        kill_button,
        delete,
        delete_button,
        open,
        folder,
        join,
        play_join,
        eula_title,
        eula_text,
        eula_button,
        stop_button,
        stopped,
        starting,
        running,
        stopping,
        crashed,
        orphaned,
        unknown,
        orphan_text,
        open_warning,
        needs_stop,
        wait,
        kill_text,
        delete_text,
        tab_console,
        tab_players,
        tab_settings,
        tab_world,
        tab_mods,
        tab_plugins,
        waits_unknown,
        find_lines,
        all,
        warnings,
        errors,
        this_start,
        start_before,
        command,
        command_off,
        command_before,
        send,
        no_output,
        address,
        only_here,
        for_network,
        local_network,
        public,
        public_asking,
        public_text,
        copy,
        this_run,
        players,
        nobody,
        while_running,
        process,
        restarts,
        memory,
        online_word,
        whitelist,
        operators,
        bans,
        player_name,
        name_or_ip,
        reason,
        add,
        kick,
        ban,
        make_op,
        deop,
        pardon,
        remove,
        empty_list,
        lists_stopped,
        sent,
        removed,
        op_text,
        ban_text,
        launch_settings,
        properties,
        ram,
        ram_help,
        java,
        java_help,
        jvm,
        auto_restart,
        keep,
        keep_help,
        icon,
        search_properties,
        hidden,
        show,
        hide,
        new_secret,
        default,
        save,
        discard,
        saved,
        bad_port,
        bad_keep,
        program,
        change,
        change_title,
        change_text,
        change_button,
        core,
        version,
        build,
        newest,
        builds_loading,
        no_build,
        downgrade,
        downloading,
        libraries,
        installer,
        backups,
        back_up,
        keep_newest,
        restore,
        restore_button,
        no_backups,
        restore_text,
        prune_title,
        prune_button,
        datapacks,
        pack_path,
        pack_path_help,
        reload,
        no_packs,
        no_datapacks_here,
        delete_file_button,
        file_text,
        restored,
        add_file,
        jar_path,
        upgrade,
        plan_title,
        planning,
        up_to_date,
        apply,
        anyway,
        find,
        no_content,
        vanilla,
        vanilla_text,
        not_jar,
        on,
        want,
        plain,
        mods,
        plugins,
        from_pack,
        pack_file,
        pack_help,
        name,
        pack_name_help,
        name_and_icon,
        connect,
        local,
        every,
        one,
        one_help,
        port,
        rules,
        gamemode,
        difficulty,
        max_players,
        seed,
        advanced,
        motd,
        white_list,
        accounts,
        other,
        eula,
        eula_why,
        eula_link,
        eula_needed,
        create,
        forward,
        log4shell,
        folia,
        versions_failed,
        bad_name,
        bad_version,
        bad_line,
        bad_address,
        bad_pack,
        own,
        own_help,
        server_jar,
        loads,
        loads_auto,
        loads_mods,
        loads_plugins,
        loads_question,
        loads_text,
        choose_loader,
        not_set_up,
        set_up,
    }

    pub fn set_up_what(name: &str) -> String {
        lang::fill("hosting.set_up_what", &[("name", &name)])
    }

    pub fn setting_up(name: &str) -> String {
        lang::fill("hosting.setting_up", &[("name", &name)])
    }

    pub fn not_ready(name: &str, error: &str) -> String {
        lang::fill("hosting.not_ready", &[("name", &name), ("error", &error)])
    }

    pub fn friends_of(name: &str) -> String {
        lang::fill("hosting.friends_of", &[("name", &name)])
    }

    pub fn friends_forward(port: u16) -> String {
        lang::fill("hosting.friends_forward", &[("port", &port)])
    }

    pub fn setting(key: &str) -> String {
        lang::fill("hosting.setting", &[("key", &key)])
    }

    pub fn was_set(key: &str) -> String {
        lang::fill("hosting.was_set", &[("key", &key)])
    }

    pub fn stop_what(name: &str) -> String {
        lang::fill("hosting.stop_what", &[("name", &name)])
    }

    pub fn restart_what(name: &str) -> String {
        lang::fill("hosting.restart_what", &[("name", &name)])
    }

    pub fn gone(players: &str) -> String {
        lang::fill("hosting.gone", &[("players", &players)])
    }

    pub fn kill_what(name: &str) -> String {
        lang::fill("hosting.kill_what", &[("name", &name)])
    }

    pub fn delete_what(name: &str) -> String {
        lang::fill("hosting.delete_what", &[("name", &name)])
    }

    pub fn deleting(name: &str) -> String {
        lang::fill("hosting.deleting", &[("name", &name)])
    }

    pub fn deleted(name: &str) -> String {
        lang::fill("hosting.deleted", &[("name", &name)])
    }

    pub fn failed(name: &str, text: &str) -> String {
        format!("{name}: {text}")
    }

    pub fn online(count: usize, max: &str) -> String {
        lang::fill("hosting.online", &[("count", &count), ("max", &max)])
    }

    pub fn exit(exit: &str) -> String {
        lang::fill("hosting.exit", &[("exit", &exit)])
    }

    pub fn join_from(instance: &str, address: &str) -> String {
        format!("{address} · {instance}")
    }

    // One server

    pub fn waits(changes: &str) -> String {
        lang::fill("hosting.waits", &[("changes", &changes)])
    }

    // Console

    pub fn found(count: usize) -> String {
        lang::count("hosting.found", count as u64, &[])
    }

    // Players

    pub fn op_what(name: &str) -> String {
        lang::fill("hosting.op_what", &[("name", &name)])
    }

    pub fn ban_what(name: &str) -> String {
        lang::fill("hosting.ban_what", &[("name", &name)])
    }

    // Settings

    pub fn saving(name: &str) -> String {
        lang::fill("hosting.saving", &[("name", &name)])
    }

    pub fn changing(name: &str) -> String {
        lang::fill("hosting.changing", &[("name", &name)])
    }

    pub fn changed(name: &str, version: &str) -> String {
        lang::fill("hosting.changed", &[("name", &name), ("version", &version)])
    }

    // World

    pub fn restore_what(backup: &str) -> String {
        lang::fill("hosting.restore_what", &[("backup", &backup)])
    }

    pub fn prune_text(keep: u32) -> String {
        lang::fill("hosting.prune_text", &[("keep", &keep)])
    }

    pub fn backing_up(name: &str) -> String {
        lang::fill("hosting.backing_up", &[("name", &name)])
    }

    pub fn backed_up(id: &str, removed: usize) -> String {
        let with: [(&str, &dyn Display); 2] = [("id", &id), ("removed", &removed)];
        match removed {
            0 => lang::fill("hosting.backed_up_as", &with),
            _ => lang::fill("hosting.backed_up_pruned", &with),
        }
    }

    pub fn restoring(name: &str) -> String {
        lang::fill("hosting.restoring", &[("name", &name)])
    }

    pub fn adding(what: &str) -> String {
        lang::fill("hosting.adding", &[("what", &what)])
    }

    pub fn added(what: &str) -> String {
        lang::fill("hosting.added", &[("what", &what)])
    }

    pub fn delete_file(name: &str) -> String {
        lang::fill("hosting.delete_file", &[("name", &name)])
    }

    // Mods or plugins

    pub fn exists(name: &str) -> String {
        lang::fill("hosting.exists", &[("name", &name)])
    }

    pub fn unknown_files(count: usize) -> String {
        lang::fill("hosting.unknown_files", &[("count", &count)])
    }

    pub fn upgraded(upgraded: usize, added: usize) -> String {
        lang::fill(
            "hosting.upgraded",
            &[("upgraded", &upgraded), ("added", &added)],
        )
    }

    pub fn upgrading(name: &str) -> String {
        lang::fill("hosting.upgrading", &[("name", &name)])
    }

    // New server

    pub fn creating(name: &str) -> String {
        lang::fill("hosting.creating", &[("name", &name)])
    }

    pub fn created(name: &str) -> String {
        lang::fill("hosting.created", &[("name", &name)])
    }
    pub fn uptime(text: &str, time: &str) -> String {
        lang::fill("hosting.uptime", &[("text", &text), ("time", &time)])
    }

    pub fn renaming(name: impl Display) -> String {
        lang::fill("hosting.renaming", &[("name", &name)])
    }

    pub fn renamed(name: impl Display) -> String {
        lang::fill("hosting.renamed", &[("name", &name)])
    }

    pub fn copying_server(name: impl Display) -> String {
        lang::fill("hosting.copying_server", &[("name", &name)])
    }

    pub fn copied_server(name: impl Display) -> String {
        lang::fill("hosting.copied_server", &[("name", &name)])
    }

    pub fn importing_world(name: impl Display) -> String {
        lang::fill("hosting.importing_world", &[("name", &name)])
    }

    pub fn world_imported(name: impl Display) -> String {
        lang::fill("hosting.world_imported", &[("name", &name)])
    }

    pub fn world_imported_backup(name: impl Display, backup: impl Display) -> String {
        lang::fill(
            "hosting.world_imported_backup",
            &[("name", &name), ("backup", &backup)],
        )
    }
}

// Settings
pub mod settings {
    use crate::gui::lang;
    use std::fmt::Display;
    super::texts! {
        "settings";
        updates,
        check_updates,
        checking_updates,
        open_release,
        check_on_open,
        offline_no_check,
        app_menu,
        menu_add,
        menu_remove,
        menu_added,
        menu_removed,
        subtitle,
        reload,
        folders,
        not_moved,
        change,
        to_default,
        environment,
        read_only,
        made_when_needed,
        folder_word,
        not_moved_help,
        not_absolute,
        save,
        saved,
        check_setup,
        run_check,
        network,
        checking,
        ok,
        warning,
        reached,
        not_asked,
        network_part,
        offline,
        offline_about,
        open_appearance,
        open_clean,
        file,
        copy,
        restore,
        restore_title,
        restore_text,
        restore_button,
        restoring,
        restored,
        unreadable,
        about,
        folder_versions,
        folder_versions_about,
        folder_assets,
        folder_assets_about,
        folder_libraries,
        folder_libraries_about,
        folder_accounts,
        folder_accounts_about,
        folder_java,
        folder_java_about,
        folder_servers,
        folder_servers_about,
        folder_instances,
        folder_instances_about,
    }

    pub fn folder(key: &str) -> (&'static str, &'static str) {
        match key {
            "versions_path" => (folder_versions(), folder_versions_about()),
            "assets_path" => (folder_assets(), folder_assets_about()),
            "libs_path" => (folder_libraries(), folder_libraries_about()),
            "auth_path" => (folder_accounts(), folder_accounts_about()),
            "runtime_path" => (folder_java(), folder_java_about()),
            "servers_path" => (folder_servers(), folder_servers_about()),
            _ => (folder_instances(), folder_instances_about()),
        }
    }

    pub fn folder_title(name: &str) -> String {
        lang::fill("settings.folder_title", &[("name", &name)])
    }

    pub fn saving(name: &str) -> String {
        lang::fill("settings.saving", &[("name", &name)])
    }

    pub fn default_is(path: &str) -> String {
        lang::fill("settings.default_is", &[("path", &path)])
    }

    pub fn overridden(key: &str) -> String {
        lang::fill(
            "settings.overridden",
            &[("name", &key.trim_end_matches("_path").to_uppercase())],
        )
    }

    pub fn not_reached(error: &str) -> String {
        lang::fill("settings.not_reached", &[("error", &error)])
    }

    pub fn up_to_date(version: impl Display) -> String {
        lang::fill("settings.up_to_date", &[("version", &version)])
    }

    pub fn newer_release(version: impl Display) -> String {
        lang::fill("settings.newer_release", &[("version", &version)])
    }
}

// Discord
#[cfg(feature = "discord")]
pub mod discord {
    use std::borrow::Cow;

    use crate::gui::lang;
    use crate::shared::discord::{Cell, Key, State};
    use crate::shared::text::clean;

    super::texts! {
        "discord";
        title,
        subtitle,
        show,
        about,
        configure,
        activity,
        general,
        state_launcher,
        state_install,
        state_singleplayer,
        state_multiplayer,
        when_launcher,
        when_install,
        when_singleplayer,
        when_multiplayer,
        defaults,
        all_defaults,
        line1,
        line2,
        no_line,
        line_help,
        insert,
        large,
        small,
        own_link,
        picture_minecraft,
        picture_launcher,
        picture_server,
        picture_player,
        picture_cover,
        picture_loader,
        picture_none,
        time,
        time_help,
        button1,
        button2,
        opens,
        opens_modpack_or_rml,
        opens_modpack,
        opens_join,
        opens_rml,
        opens_profile,
        opens_none,
        buttons_help,
        hide_address,
        hide_address_about,
        hide_world,
        hide_world_about,
        hide_nick,
        hide_nick_about,
        idle,
        idle_about,
        value_instance,
        value_version,
        value_loader,
        value_account,
        value_mods,
        value_stage,
        value_percent,
        value_world,
        value_server,
        value_server_name,
        value_players,
        value_max,
        value_action,
        card,
        example,
        playing,
        all_off,
        off_nothing,
        fix_first,
        not_running,
        no_application,
        wrong_empty,
        wrong_control,
    }

    pub fn state(state: State) -> &'static str {
        match state {
            State::Launcher => state_launcher(),
            State::Install => state_install(),
            State::Singleplayer => state_singleplayer(),
            State::Multiplayer => state_multiplayer(),
        }
    }

    pub fn when(state: State) -> &'static str {
        match state {
            State::Launcher => when_launcher(),
            State::Install => when_install(),
            State::Singleplayer => when_singleplayer(),
            State::Multiplayer => when_multiplayer(),
        }
    }

    /// The name of a key and what it does.
    pub fn key(key: Key) -> (&'static str, &'static str) {
        match key.name() {
            "hide-address" => (hide_address(), hide_address_about()),
            "hide-world" => (hide_world(), hide_world_about()),
            "hide-nick" => (hide_nick(), hide_nick_about()),
            "idle" => (idle(), idle_about()),
            other => (other, ""),
        }
    }

    /// A picture, or what a button opens. What is not known stays as `about` has it.
    pub fn choice(cell: Cell, name: &str, about: &'static str) -> &'static str {
        match (cell, name) {
            (Cell::Picture(..), "minecraft") => picture_minecraft(),
            (Cell::Picture(..), "launcher") => picture_launcher(),
            (Cell::Picture(..), "server") => picture_server(),
            (Cell::Picture(..), "player") => picture_player(),
            (Cell::Picture(..), "cover") => picture_cover(),
            (Cell::Picture(..), "loader") => picture_loader(),
            (Cell::Picture(..), "none") => picture_none(),
            (_, "modpack or rml") => opens_modpack_or_rml(),
            (_, "modpack") => opens_modpack(),
            (_, "join") => opens_join(),
            (_, "rml") => opens_rml(),
            (_, "profile") => opens_profile(),
            (_, "none") => opens_none(),
            _ => about,
        }
    }

    pub fn value(name: &str, about: &'static str) -> &'static str {
        match name {
            "instance" => value_instance(),
            "version" => value_version(),
            "loader" => value_loader(),
            "account" => value_account(),
            "mods" => value_mods(),
            "stage" => value_stage(),
            "percent" => value_percent(),
            "world" => value_world(),
            "server" => value_server(),
            "server_name" => value_server_name(),
            "players" => value_players(),
            "max" => value_max(),
            "action" => value_action(),
            _ => about,
        }
    }

    pub fn off_instead(shown: State) -> String {
        lang::fill("discord.off_instead", &[("state", &state(shown))])
    }

    /// One of the obstacles, which are English for the terminal too.
    pub fn not_shown(reason: &str) -> String {
        match reason {
            "Discord is not running" => not_running().into(),
            "this build of rml has no Discord application" => no_application().into(),
            other => lang::fill("discord.not_shown", &[("reason", &clean(other))]),
        }
    }

    /// What is wrong with a field, which is English for the terminal too.
    pub fn wrong(error: &str) -> Cow<'_, str> {
        known(error).unwrap_or_else(|| clean(error).into())
    }

    fn known(error: &str) -> Option<Cow<'_, str>> {
        let up_to = |key: &str, most: &str| Some(lang::fill(key, &[("most", &most)]).into());
        if error.starts_with("invalid idle ") {
            let (_, most) = error.strip_suffix(')')?.rsplit_once(" to ")?;
            return up_to("discord.wrong_idle", most);
        }
        // The prefix names the state and the field, which are on the screen
        let (_, said) = error.split_once(": ")?;
        if said.starts_with("invalid picture ") || said.starts_with("invalid button ") {
            let (_, rest) = said.rsplit_once(" a link of up to ")?;
            return up_to("discord.wrong_link", rest.split_once(' ')?.0);
        }
        if let Some((name, states)) = said.split_once(" is only for ") {
            let has = |one: &State| states.split([',', ' ']).any(|word| word == one.name());
            let states: Vec<&str> = State::ALL.into_iter().filter(has).map(state).collect();
            let states = states.join(", ");
            return Some(
                lang::fill("discord.only_for", &[("name", &name), ("states", &states)]).into(),
            );
        }
        if let Some(rest) = said.strip_prefix("there is no ") {
            let (name, _) = rest.split_once("; ")?;
            return Some(lang::fill("discord.no_value", &[("name", &name)]).into());
        }
        if let Some((_, rest)) = said.split_once(" has at most ") {
            return up_to("discord.too_long", rest.split_once(' ')?.0);
        }
        if said.contains(" cannot be empty") {
            return Some(wrong_empty().into());
        }
        let control = said.ends_with(" cannot have line breaks or control characters");
        control.then(|| wrong_control().into())
    }
}

// Commands
pub mod commands {
    use crate::gui::lang;
    super::texts! {
        "commands";
        subtitle,
        find,
        none_matches,
        arguments,
        output,
        output_running,
        choose,
        choose_text,
        no_arguments,
        required,
        suggest,
        not_set,
        clear,
        run,
        run_it,
        nothing_ran,
        busy,
        cannot_run,
        in_terminal,
        #[cfg(all(unix, not(target_os = "macos")))] no_terminal,
        needs_terminal,
        exposes,
        offline_ip,
    }

    pub fn default_is(value: &str) -> String {
        lang::fill("commands.default_is", &[("value", &value)])
    }

    pub fn more(count: usize) -> String {
        lang::fill("commands.more", &[("count", &count)])
    }

    pub fn confirm_title(command: &str) -> String {
        lang::fill("commands.confirm_title", &[("command", &command)])
    }

    pub fn running(line: &str) -> String {
        lang::fill("commands.running", &[("line", &line)])
    }

    pub fn done(line: &str) -> String {
        lang::fill("commands.done", &[("line", &line)])
    }

    pub fn failed(line: &str, error: &str) -> String {
        lang::fill("commands.failed", &[("line", &line), ("error", &error)])
    }
}

// Appearance
/// Paths: opening, copying and choosing them.
pub mod path {
    super::texts! {
        "path";
        open,
        show,
        copy,
        copied,
        browse,
        file,
        folder,
        no_picker,
        images,
        json,
        archives,
        jars,
        zips,
    }
}

pub mod appearance {
    use crate::gui::lang;
    super::texts! {
        "appearance";
        role_tabs,
        role_brand,
        role_hints,
        role_components,
        role_panel_title,
        role_panel_border,
        role_selection,
        role_background_effects,
        role_accent,
        role_info,
        role_warning,
        role_error,
        role_success,
        role_special,
        role_quiet,
        role_background,
        role_surface,
        role_raised,
        role_overlay,
        role_sunken,
        role_text,
        role_muted,
        role_line,
        role_primary,
        language,
        language_text,
        language_system,
        subtitle,
        mode,
        mode_about,
        dark,
        light,
        system,
        theme,
        new_theme,
        edit,
        copy,
        delete,
        deleted,
        name,
        roles,
        dark_colors,
        light_colors,
        derived,
        save_theme,
        discard,
        saved,
        bad_color,
        use_word,
        in_use,
        import_theme,
        export_theme,
        background,
        effect,
        effect_about,
        off,
        motion,
        motion_about,
        less_motion,
        picture,
        picture_about,
        choose_picture,
        remove_picture,
        dim,
        dim_about,
        shape,
        font_word,
        font_about,
        scale,
        scale_about,
        density,
        density_about,
        compact,
        cozy,
        comfortable,
        corners,
        corners_about,
        navigation,
        position,
        position_about,
        left,
        top,
        icons,
        sections,
        up,
        down,
        shown,
        hidden,
        home,
        blocks,
        library,
        library_about,
        grid,
        list,
        all_preferences,
        export,
        import,
        reset,
        reset_title,
        reset_text,
        reset_button,
        file,
        full_path,
        new_file,
        not_absolute,
        ok,
        exported,
        applied,
        no_name,
        no_such_file,
        font_mono,
        font_system,
        block_play,
        block_recent,
        block_updates,
        block_servers,
        block_discover,
        block_screenshots,
        stars,
        ender_rain,
        fireflies,
        snow,
    }

    /// The name of a colour of a theme.
    pub fn role(key: &str) -> &str {
        match key {
            "tabs" => role_tabs(),
            "brand" => role_brand(),
            "hints" => role_hints(),
            "components" => role_components(),
            "panel_title" => role_panel_title(),
            "panel_border" => role_panel_border(),
            "selection" => role_selection(),
            "background_effects" => role_background_effects(),
            "accent" => role_accent(),
            "info" => role_info(),
            "warning" => role_warning(),
            "error" => role_error(),
            "success" => role_success(),
            "special" => role_special(),
            "quiet" => role_quiet(),
            "background" => role_background(),
            "surface" => role_surface(),
            "raised" => role_raised(),
            "overlay" => role_overlay(),
            "sunken" => role_sunken(),
            "text" => role_text(),
            "muted" => role_muted(),
            "line" => role_line(),
            "primary" => role_primary(),
            other => other,
        }
    }
    use crate::gui::prefs::{Font, HomeBlock};

    pub fn font(font: Font) -> &'static str {
        match font {
            Font::Inter => "Inter",
            Font::Manrope => "Manrope",
            Font::Mono => font_mono(),
            Font::System => font_system(),
        }
    }

    pub fn block(block: HomeBlock) -> &'static str {
        match block {
            HomeBlock::Play => block_play(),
            HomeBlock::Instances => block_recent(),
            HomeBlock::Updates => block_updates(),
            HomeBlock::Servers => block_servers(),
            HomeBlock::Discover => block_discover(),
            HomeBlock::Screenshots => block_screenshots(),
        }
    }

    pub fn copy_of(name: &str) -> String {
        lang::fill("appearance.copy_of", &[("name", &name)])
    }

    pub fn delete_title(name: &str) -> String {
        lang::fill("appearance.delete_title", &[("name", &name)])
    }

    pub fn delete_text(path: &str) -> String {
        lang::fill("appearance.delete_text", &[("path", &path)])
    }

    pub fn imported(name: &str) -> String {
        lang::fill("appearance.imported", &[("name", &name)])
    }

    pub fn taken(name: &str) -> String {
        lang::fill("appearance.taken", &[("name", &name)])
    }

    pub fn broken(path: &str) -> String {
        lang::fill("appearance.broken", &[("path", &path)])
    }

    pub fn not_written(path: &str, error: &str) -> String {
        lang::fill(
            "appearance.not_written",
            &[("path", &path), ("error", &error)],
        )
    }

    pub fn not_a_picture(path: &str) -> String {
        lang::fill("appearance.not_a_picture", &[("path", &path)])
    }
}

// Command palette
pub mod palette {
    use crate::gui::lang;
    super::texts! {
        "palette";
        open,
        placeholder,
        pages,
        instances,
        servers,
        actions,
        themes,
        move_word,
        open_it,
        close,
        nothing_text,
        new_instance,
        import,
        new_server,
        light,
        dark,
        effects_on,
        effects_off,
    }

    pub fn nothing(query: &str) -> String {
        lang::fill("palette.nothing", &[("query", &query)])
    }

    pub fn theme(name: &str) -> String {
        lang::fill("palette.theme", &[("name", &name)])
    }
}

// The account menu
pub mod account {
    super::texts! {
        "account";
        none,
        accounts,
        skins,
    }
}
