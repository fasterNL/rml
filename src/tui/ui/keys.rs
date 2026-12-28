//! What the keys do: the help and the line at the bottom.

#[cfg(feature = "server")]
use super::super::app::HostTab;
use super::super::app::{AccountTab, App, Overlay, Page, Screen, VersionTab};
use super::super::form::{Kind, Value};
#[cfg(feature = "server")]
use rmlib::extra::server::ServerState;

type Keys = &'static [(&'static str, &'static str)];

const EVERYWHERE: Keys = &[
    ("C", "cycle the launcher theme"),
    ("B", "toggle background effects"),
    ("1-9, Tab", "switch screen"),
    ("j/k, arrows", "move"),
    ("PgUp/PgDn", "move a page"),
    ("g/G", "first, last"),
    ("/", "filter the list or search"),
    ("m", "more actions"),
    ("Esc", "close, cancel, back"),
    ("!", "output of the last command"),
    ("?", "this help"),
    ("Ctrl+L", "redraw"),
    ("q, Ctrl+C", "quit"),
];

fn screen_keys(screen: Screen) -> Keys {
    match screen {
        Screen::Library => &[
            ("p / P", "play / play offline"),
            ("o", "launch with options"),
            ("Enter", "mods, packs, worlds, servers and more"),
            ("i", "all details"),
            ("n", "new instance"),
            ("e", "edit the instance"),
            ("c", "copy"),
            ("s", "snapshot"),
            ("r", "roll back to a snapshot"),
            ("d", "delete, or take a directory off the list"),
            ("a", "add a game directory"),
            ("R", "reload"),
        ],
        Screen::Content => &[
            ("h/l, [ ]", "mods, packs, worlds, servers and more"),
            ("Space, Enter", "enable or disable"),
            ("a", "add a mod, pack or shader file from disk"),
            ("d", "remove, keeping a backup"),
            ("u", "check mods, packs or shaders for upgrades"),
            ("i", "find more on Modrinth or CurseForge"),
            ("p", "play; on a world, open it"),
            ("b", "back up a world"),
            ("r, Enter", "backups of a world"),
            ("Enter", "open a screenshot in a viewer"),
            ("d", "on a screenshot: delete for good"),
            ("p, Enter", "on a server: play and join it"),
            ("n", "add a server"),
            ("d", "on a server: remove it"),
            ("R", "reload"),
        ],
        Screen::Modrinth => &[
            ("/", "edit the query; Enter searches"),
            ("c", "CurseForge; again: Modrinth"),
            ("t / T", "next, previous project type"),
            ("s", "sort"),
            ("f", "all filters"),
            ("x", "drop all filters; again: fit the selection"),
            ("n / N", "next, previous page"),
            ("Enter", "details and pictures"),
            ("i", "install into the selection: choose a version"),
            ("d", "dependencies, required and optional"),
            #[cfg(feature = "server")]
            ("Esc", "for a server: back to Hosting"),
        ],
        Screen::Versions => &[
            ("h/l, [ ]", "Minecraft, loaders, Java"),
            ("s", "releases, snapshots, all, installed"),
            ("i, Enter", "install"),
            ("n", "new instance of the version"),
            ("v / V", "verify / verify and repair"),
            ("J", "the Java a Minecraft version needs"),
            ("d", "remove"),
            ("R", "reload"),
        ],
        Screen::Accounts => &[
            ("h/l, [ ]", "game accounts, skin site login, skins"),
            ("n", "game: sign in with Microsoft"),
            ("e / b", "game: sign in to Ely.by here / in a browser"),
            ("u, Enter", "game: play the selected instance with it"),
            ("r", "game: renew the Microsoft session of the account"),
            ("s / S", "game: make it the default / have no default"),
            ("o", "game: add an offline name"),
            ("b", "skin site: take the login from a browser"),
            ("k", "skin site: enter a key"),
            ("d", "delete the account, login or skin"),
            ("f, /", "skins: search by tag, kind, colour, uploader"),
            ("w", "skins: the one you wear now"),
            ("v", "skins: with or without the outer layer"),
            ("s", "skins: catalogue, mine, wardrobe, worn"),
            ("n / N", "skins: next, previous page"),
            ("a, Enter", "skins: wear"),
            ("U, e, D", "skins: upload, edit, download"),
            ("t", "skins: take off"),
        ],
        Screen::Logs => &[
            ("f", "follow the end"),
            ("/", "search"),
            ("n / N", "next, previous match"),
            ("h/l", "scroll sideways"),
            ("s", "rml-latest.log, latest.log, crash report"),
            ("c", "crash analysis"),
            ("R", "reload"),
        ],
        Screen::Settings => &[
            (
                "Enter",
                "choose theme or effect, switch, change directory or Discord",
            ),
            ("u", "back to the default"),
            ("w", "keep a directory given for this session"),
            ("R", "reload"),
        ],
        #[cfg(feature = "server")]
        Screen::Hosting => &[
            ("j/k, arrows", "choose a server"),
            ("h/l, [ ]", "console, players, settings, mods, world"),
            ("n", "new server"),
            ("Enter", "on a folder that is not set up: make it a server"),
            ("s", "start or stop"),
            ("r", "restart"),
            ("p", "play the selection and join"),
            ("d", "delete a stopped server"),
            ("w", "why a crashed server crashed"),
            ("i", "public IP: asks api.ipify.org"),
            ("m", "edit, backup, log, send, rename, copy, world, force"),
            ("a", "players: add; world: add data pack"),
            ("b", "world: back up"),
            ("Enter", "players: change the list"),
            ("Enter, r", "world: restore a backup"),
            ("a", "mods, plugins: search Modrinth for the server"),
            ("u", "mods, plugins: upgrade all"),
            ("Enter", "mods, plugins: into the list, or search"),
            ("Space, d", "mods, plugins: on/off, delete"),
            ("Space, d", "data pack: on/off, delete"),
            ("Enter", "type a command / go into settings"),
            ("Up/Down", "command line: earlier commands"),
            ("PgUp/PgDn", "scroll the console; Home, End"),
            ("/", "search the console"),
            ("Enter, Up, Down", "search: older, older, newer match"),
            ("Enter", "settings: change the line"),
            ("Esc", "leave the command line or settings"),
            ("R", "reload"),
        ],
        Screen::Commands => &[
            ("/", "find a command"),
            ("Enter", "open its form"),
            ("Up/Down", "form: move between arguments"),
            ("Tab, Shift+Tab", "form: choose a suggestion"),
            ("Left/Right, Space", "form: switch or choose"),
            ("Enter", "form: run"),
            ("Esc", "output: stop the command"),
            ("b", "output: leave it running in the background"),
        ],
    }
}

pub fn help(screen: Screen) -> Page {
    let mut lines = Vec::new();
    let mut section = |title: &str, keys: Keys| {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(format!("# {title}"));
        lines.extend(keys.iter().map(|(key, what)| format!("{key:<18} {what}")));
    };
    // The screen it was asked for comes first
    section(screen.title(), screen_keys(screen));
    section("Everywhere", EVERYWHERE);
    for &other in Screen::ALL.iter().filter(|s| **s != screen) {
        section(other.title(), screen_keys(other));
    }
    Page::new("Help", lines)
}

/// The keys that matter now, the most useful first.
pub fn hints(app: &App) -> Keys {
    match &app.overlay {
        Overlay::Confirm { .. } => &[("y", "yes"), ("n", "no")],
        Overlay::Prompt { .. } => &[("Enter", "ok"), ("Esc", "cancel")],
        Overlay::Snapshots { .. } => &[
            ("Enter", "roll back to it"),
            ("d", "delete"),
            ("Esc", "close"),
        ],
        Overlay::Backups { .. } => &[("Enter", "restore"), ("Esc", "close")],
        Overlay::Dependencies { .. } => &[
            ("Space", "choose"),
            ("o", "all optional"),
            ("i", "install"),
            ("Enter", "details"),
            ("/", "find"),
            ("Esc", "close"),
        ],
        Overlay::Releases { .. } => &[
            ("Enter", "install this version"),
            ("d", "dependencies"),
            ("/", "find"),
            ("Esc", "close"),
        ],
        Overlay::Project(view) if view.picture.is_some() => {
            &[("←/→", "pictures"), ("i", "install"), ("Esc", "text")]
        }
        Overlay::Project(_) => &[
            ("i", "install"),
            ("d", "dependencies"),
            ("g", "pictures"),
            ("v", "versions"),
            ("j/k", "scroll"),
            ("Esc", "close"),
        ],
        Overlay::Plan(view) if view.again.is_some() && !view.empty && !view.blocked => &[
            ("y", "apply without them"),
            ("D", "look in the downloads"),
            ("n", "cancel"),
        ],
        Overlay::Plan(view) if view.again.is_some() => {
            &[("D", "look in the downloads"), ("Esc", "close")]
        }
        Overlay::Plan(view) if !view.empty && !view.blocked => &[("y", "apply"), ("n", "cancel")],
        Overlay::Plan(_) | Overlay::Help(_) => &[("j/k", "scroll"), ("Esc", "close")],
        Overlay::Menu { .. } => &[("Enter", "open"), ("/", "find"), ("Esc", "close")],
        Overlay::ThemePicker { .. } => &[
            ("j/k, arrows", "preview theme"),
            ("Enter", "apply theme"),
            ("Esc", "discard preview"),
        ],
        Overlay::BackgroundPicker(_) => &[
            ("j/k, arrows", "preview effect"),
            ("Enter", "apply effect"),
            ("Esc", "discard preview"),
        ],
        #[cfg(feature = "discord")]
        Overlay::Discord(view) if !view.current().cell.names().is_empty() => &[
            ("Enter", "save"),
            ("←/→", "choose"),
            ("Tab", "state"),
            ("↑/↓", "field"),
            ("Ctrl+R", "default"),
            ("Esc", "discard"),
        ],
        #[cfg(feature = "discord")]
        Overlay::Discord(view) if !view.current().cell.is_typed() => &[
            ("Enter", "save"),
            ("Space", "switch"),
            ("Tab", "state"),
            ("↑/↓", "field"),
            ("Ctrl+R", "default"),
            ("Esc", "discard"),
        ],
        #[cfg(feature = "discord")]
        Overlay::Discord(_) => &[
            ("Enter", "save"),
            ("Tab", "state"),
            ("↑/↓", "field"),
            ("Ctrl+U", "clear"),
            ("Ctrl+R", "default"),
            ("Esc", "discard"),
        ],
        Overlay::Form(form) | Overlay::Filters(form) => {
            let run = matches!(app.overlay, Overlay::Form(_));
            let chosen = matches!(
                form.values.get(form.at),
                Some(Value::Flag(_) | Value::Choice(_))
            );
            let optional = form
                .spec
                .fields
                .get(form.at)
                .is_some_and(|f| f.kind == Kind::Optional);
            match (run, chosen || optional) {
                (true, true) => &[
                    ("Enter", "run"),
                    ("←/→, Tab", "change"),
                    ("↑/↓", "argument"),
                    ("Esc", "close"),
                ],
                (true, false) => &[
                    ("Enter", "run"),
                    ("↑/↓", "argument"),
                    ("Tab", "suggestion"),
                    ("Ctrl+U", "clear"),
                    ("Esc", "close"),
                ],
                (false, true) => &[
                    ("Enter", "search"),
                    ("←/→", "change"),
                    ("↑/↓", "filter"),
                    ("Esc", "close"),
                ],
                (false, false) => &[
                    ("Enter", "search"),
                    ("↑/↓", "filter"),
                    ("Ctrl+U", "clear"),
                    ("Esc", "close"),
                ],
            }
        }
        Overlay::Terminal if app.terminal.as_ref().is_some_and(|t| t.running()) => &[
            ("Ctrl+C", "stop"),
            ("Esc", "background"),
            ("PgUp/PgDn", "scroll"),
        ],
        Overlay::Terminal => &[("Enter", "close"), ("j/k, PgUp/PgDn", "scroll")],
        Overlay::Console if app.console.outcome.is_none() => {
            &[("Esc", "stop"), ("b", "background"), ("j/k", "scroll")]
        }
        Overlay::Console => &[("Esc", "close"), ("j/k", "scroll"), ("g/G", "start, end")],
        Overlay::None if app.typing() => match app.screen {
            Screen::Modrinth => &[
                ("Enter", "search"),
                ("↓", "results"),
                ("Esc", "stop typing"),
                ("Tab", "next screen"),
            ],
            Screen::Logs => &[("Enter", "find"), ("Esc", "cancel")],
            Screen::Commands => &[("Enter", "open"), ("↑/↓", "move"), ("Esc", "clear")],
            #[cfg(feature = "server")]
            Screen::Hosting if app.hosting.console.editing => &[
                ("Enter", "older match"),
                ("↓", "newer"),
                ("Esc", "close search"),
            ],
            #[cfg(feature = "server")]
            Screen::Hosting => &[
                ("Enter", "send"),
                ("↑/↓", "history"),
                ("Esc", "leave the line"),
                ("PgUp/PgDn", "scroll"),
            ],
            _ => &[("Enter", "keep"), ("↑/↓", "move"), ("Esc", "clear")],
        },
        Overlay::None => match app.screen {
            Screen::Library if app.library.is_empty() => {
                &[("n", "new instance"), ("a", "add directory"), ("?", "help")]
            }
            Screen::Library => &[
                ("p", "play"),
                ("o", "options"),
                ("i", "info"),
                ("n", "new"),
                ("e", "edit"),
                ("s", "snapshot"),
                ("d", "delete"),
                ("m", "more"),
                ("/", "filter"),
                ("?", "help"),
            ],
            Screen::Content if app.kind.is_worlds() => &[
                ("p", "play it"),
                ("b", "back up"),
                ("r", "restore"),
                ("←/→", "kind"),
                ("m", "more"),
                ("?", "help"),
            ],
            Screen::Content if app.kind.is_servers() => &[
                ("Enter", "join"),
                ("n", "add"),
                ("d", "remove"),
                ("←/→", "kind"),
                ("m", "more"),
                ("?", "help"),
            ],
            Screen::Content if app.kind.is_screenshots() => &[
                ("Enter", "open"),
                ("d", "delete"),
                ("←/→", "kind"),
                ("m", "more"),
                ("/", "filter"),
                ("?", "help"),
            ],
            Screen::Content => &[
                ("Space", "on/off"),
                ("u", "upgrades"),
                ("i", "install"),
                ("a", "add file"),
                ("d", "remove"),
                ("←/→", "kind"),
                ("m", "more"),
                ("/", "filter"),
                ("?", "help"),
            ],
            #[cfg(feature = "server")]
            Screen::Modrinth if app.search.server.is_some() => &[
                ("/", "search"),
                ("Enter", "details"),
                ("i", "install on server"),
                ("Esc", "leave server"),
                ("f", "filters"),
                ("n", "next page"),
                ("?", "help"),
            ],
            Screen::Modrinth => &[
                ("/", "search"),
                ("Enter", "details"),
                ("i", "install"),
                ("c", "other site"),
                ("t", "type"),
                ("s", "sort"),
                ("f", "filters"),
                ("x", "no filters"),
                ("n", "next page"),
                ("m", "more"),
                ("?", "help"),
            ],
            Screen::Versions => match app.versions.tab {
                VersionTab::Game => &[
                    ("i", "install"),
                    ("s", "show"),
                    ("n", "new instance"),
                    ("v", "verify"),
                    ("d", "remove"),
                    ("←/→", "kind"),
                    ("/", "filter"),
                    ("?", "help"),
                ],
                VersionTab::Java => &[
                    ("i", "install"),
                    ("v", "verify"),
                    ("d", "remove"),
                    ("←/→", "kind"),
                    ("m", "more"),
                    ("?", "help"),
                ],
                #[allow(unreachable_patterns)]
                _ => &[
                    ("i", "install"),
                    ("←/→", "kind"),
                    ("/", "filter"),
                    ("?", "help"),
                ],
            },
            Screen::Accounts if app.accounts.tab == AccountTab::Profiles => &[
                ("n", "Microsoft"),
                #[cfg(feature = "ely")]
                ("e", "Ely.by"),
                ("u", "use"),
                ("s", "default"),
                ("o", "offline name"),
                ("r", "renew"),
                ("d", "delete"),
                #[cfg(feature = "ely")]
                ("←/→", "skin site"),
                ("m", "more"),
                ("?", "help"),
            ],
            #[cfg(feature = "ely")]
            Screen::Accounts if app.accounts.tab == AccountTab::Site => &[
                ("b", "from a browser"),
                ("k", "enter a key"),
                ("d", "forget"),
                ("←/→", "game, skins"),
                ("m", "more"),
                ("?", "help"),
            ],
            Screen::Accounts => &[
                ("f", "search"),
                ("a", "wear"),
                ("w", "worn now"),
                ("v", "layers"),
                ("s", "source"),
                ("n", "next page"),
                ("U", "upload"),
                ("t", "take off"),
                ("←/→", "accounts"),
                ("m", "more"),
                ("?", "help"),
            ],
            Screen::Logs => &[
                ("f", "follow"),
                ("/", "find"),
                ("s", "source"),
                ("c", "crash"),
                ("←/→", "sideways"),
                ("?", "help"),
            ],
            Screen::Settings => &[
                ("Enter", "choose / change"),
                ("u", "default"),
                ("w", "keep"),
                ("m", "more"),
                ("?", "help"),
            ],
            #[cfg(feature = "server")]
            Screen::Hosting if app.hosting.list.is_empty() => &[("n", "new server"), ("?", "help")],
            #[cfg(feature = "server")]
            Screen::Hosting if app.server().is_some_and(|row| row.found.is_some()) => {
                &[("Enter", "set up"), ("n", "new"), ("?", "help")]
            }
            #[cfg(feature = "server")]
            Screen::Hosting if app.hosting.focus && app.hosting.tab == HostTab::World => &[
                ("Enter/r", "restore"),
                ("Space", "pack on/off"),
                ("d", "delete pack"),
                ("b", "back up"),
                ("Esc", "back"),
            ],
            #[cfg(feature = "server")]
            Screen::Hosting if app.hosting.focus && app.hosting.tab == HostTab::Content => &[
                ("Space", "on/off"),
                ("d", "delete"),
                ("u", "upgrade all"),
                ("a", "add"),
                ("Esc", "back"),
            ],
            #[cfg(feature = "server")]
            Screen::Hosting if app.hosting.tab == HostTab::Content => &[
                ("Enter", "choose"),
                ("a", "add"),
                ("u", "upgrade all"),
                ("s", "start/stop"),
                ("←/→", "tab"),
                ("?", "help"),
            ],
            #[cfg(feature = "server")]
            Screen::Hosting if app.hosting.focus => &[
                ("Enter", "change"),
                ("j/k", "move"),
                ("Esc", "back"),
                ("r", "restart"),
                ("?", "help"),
            ],
            #[cfg(feature = "server")]
            Screen::Hosting if app.hosting.tab == HostTab::World => &[
                ("b", "back up"),
                ("a", "data pack"),
                ("Enter", "choose"),
                ("s", "start/stop"),
                ("←/→", "tab"),
                ("?", "help"),
            ],
            #[cfg(feature = "server")]
            Screen::Hosting if app.hosting.tab == HostTab::Players => &[
                ("a", "add"),
                ("Enter", "choose"),
                ("s", "start/stop"),
                ("←/→", "tab"),
                ("?", "help"),
            ],
            #[cfg(feature = "server")]
            Screen::Hosting
                if app
                    .server()
                    .is_some_and(|row| row.state == ServerState::Crashed) =>
            {
                &[
                    ("w", "why it crashed"),
                    ("s", "start"),
                    ("m", "more"),
                    ("?", "help"),
                    ("←/→", "tab"),
                ]
            }
            #[cfg(feature = "server")]
            Screen::Hosting => &[
                ("s", "start/stop"),
                ("r", "restart"),
                ("p", "join"),
                ("n", "new"),
                ("d", "delete"),
                ("m", "more"),
                ("?", "help"),
                ("←/→", "tab"),
                ("Enter", "type/edit"),
                ("i", "public IP (api.ipify.org)"),
            ],
            Screen::Commands => &[
                ("Enter", "open"),
                ("/", "find"),
                ("!", "last output"),
                ("?", "help"),
            ],
        },
    }
}
