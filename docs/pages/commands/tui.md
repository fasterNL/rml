# tui

```sh
rml tui
```

A full-screen interface for instances, their mods, Modrinth and logs. It needs a terminal on standard input and output. `rml` without a command still prints the help.

## Screens

| Screen | What it does |
| --- | --- |
| Instances (`1`) | List and details; play, create, copy, delete, snapshot and roll back. |
| Mods (`2`) | Mods of the selected instance, marked `[on]` or `[off]`: enable, disable, remove, check and apply upgrades. |
| Search (`3`) | Modrinth mods for the instance's Minecraft version and loader; details, install with required dependencies. |
| Logs (`4`) | `rml-latest.log` and `latest.log`: scroll, follow, search, and the [crash analysis](crash.md) of the last run. |

The instance selected on the first screen is the one the other screens work on.

Upgrades and installations show their plan first and take a [snapshot](snapshots.md) before changing anything; only releases are considered. A plan with problems (an incompatibility or an unmet dependency) is not applied here: see [`mods upgrade`](mods.md). A removed mod stays next to the others as `*.removed`, as with [`resman mods remove`](resman/mods.md). Deleting, removing, restoring and applying a plan ask for `y`.

Changes run in the background, one at a time. Quitting while one runs waits for it to finish; `Ctrl+C` again abandons it, and an interrupted upgrade or rollback is then undone with `r`.

## Playing

`p` leaves the interface and runs [`rml play`](play.md) on the normal screen, so installation progress and game output look and scroll as they do there, and nothing can draw over the interface. `Ctrl+C` stops the game as usual; pressed again, it kills a game that does not end. When it ends, `Enter` returns to the interface. `P` plays offline. The instance's wrapper, environment variables and window size apply, and the time counts towards its playtime, which the details show.

## Closing and signals

Closing the terminal ends the interface, with status 129. `SIGTERM` and `SIGHUP` are passed on to a running game, which is given a few seconds before it is killed, and the time played is recorded; the status is then 128 plus the signal (143 for `SIGTERM`). A change still running gets a few seconds to finish.

## Keys

| Screen | Key | Action |
| --- | --- | --- |
| Everywhere | `1`–`4`, `Tab`, `Shift+Tab` | Switch screen |
| | `j`/`k`, arrows | Move |
| | `PgUp`/`PgDn` | Move a page |
| | `g`/`G`, `Home`/`End` | First, last |
| | `Esc` | Close, cancel (also a running search), back |
| | `?` | Help |
| | `Ctrl+L` | Redraw |
| | `q`, `Ctrl+C` | Quit |
| Instances | `p` / `P` | Play / play offline |
| | `Enter` | Show its mods |
| | `n` | New instance |
| | `c` | Copy |
| | `d` | Delete |
| | `s` | Take a snapshot |
| | `r` | Roll back to a snapshot |
| | `R` | Reload |
| Mods | `Space`, `Enter` | Enable or disable |
| | `d` | Remove, keeping a backup |
| | `u` | Check for upgrades |
| | `y` | Apply the shown plan |
| | `R` | Reload |
| Search | `/` | Edit the query |
| | `Enter` | Search; in the results, show details |
| | `i` | Install with required dependencies |
| Logs | `f` | Follow the end |
| | `/` | Search, ignoring case |
| | `n` / `N` | Next / previous match |
| | `h`/`l`, `←`/`→` | Scroll sideways |
| | `s` | Switch between `rml-latest.log` and `latest.log` |
| | `c` | Show or hide the crash analysis |
| | `R` | Reload |

In a text field `Ctrl+U` clears it. In the new instance form `Tab` moves between fields and `←`/`→` choose the loader; an empty loader version means the latest.

## Notes

- Logs show their last 1 MiB. Escape sequences and control characters are removed from logs and from text received from Modrinth, and access tokens are hidden, including values after `token=`, `token:`, `session token` and `Bearer`.
- With `NO_COLOR` set, no colours are used.
- The terminal has to be at least 30×8; the layout is made for 80×24 and larger.
- `tui` is a build feature, on by default. It enables `instances`, `modrinth` and `resman-mods`.
