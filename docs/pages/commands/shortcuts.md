# Shortcuts and playtime

## shortcut

```sh
rml instance shortcut <NAME> [--desktop]
rml instance shortcut <NAME> --remove
```

Adds the instance to the application menu (`$XDG_DATA_HOME/applications`, default `~/.local/share/applications`; on Windows, the Start menu); `--desktop` also puts the entry on the desktop. The entry runs `rml run <NAME>` with the full path of the `rml` that made it: run the command again if you move `rml`.

Shortcuts made by an earlier development build must be created again.

The entry shows the [icon](instance.md#icon) of the instance, or `applications-games` if it has none. When the icon changes, an existing entry is refreshed. On Windows it always shows the icon of `rml.exe`.

Only entries made for the instance are replaced or removed. `instance delete` removes them. Without a terminal the messages of `rml run` are not visible; the game log is in `<instance>/logs/rml-latest.log`. On Windows they are in a minimized console, which closes when `rml` ends.

Shortcuts follow the freedesktop.org standard on Linux and BSD, and are `.lnk` files on Windows. Other systems have none.

## playtime

```sh
rml instance playtime [NAME] [-j]
```

`rml run` counts how often and how long each instance was played. `instance show` and `instance list` show it too.

With `-j`: `launches`, `total_seconds`, `last_session_seconds` (of the session started last) and `last_played` (seconds since 1970, or `null`).

Time is measured by a monotonic clock, so changing the system clock does not change it. A running session saves its time every 30 seconds; if the launcher is killed (also by Ctrl+C), at most that much is lost. Two sessions at once are both counted. The data is in `<instance>/rml-playtime`; a clone starts from nothing.
