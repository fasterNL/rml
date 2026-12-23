# Shortcuts and playtime

## shortcut

```sh
rml instance shortcut <NAME> [--desktop]
rml instance shortcut <NAME> --remove
```

Adds the instance to the application menu (`$XDG_DATA_HOME/applications`, default `~/.local/share/applications`); `--desktop` also puts the entry on the desktop. The entry runs `rml play <NAME>` with the full path of the `rml` that made it: run the command again if you move `rml`.

Only entries made for the instance are replaced or removed. `instance delete` removes them. Without a terminal the messages of `play` are not visible; the game log is in `<instance>/logs/rml-latest.log`.

Shortcuts follow the freedesktop.org standard: Linux and BSD only.

## playtime

```sh
rml instance playtime [NAME] [-j]
```

`rml play` counts how often and how long each instance was played. `instance show` and `instance list` show it too.

With `-j`: `launches`, `total_seconds`, `last_session_seconds` (of the session started last) and `last_played` (seconds since 1970, or `null`).

Time is measured by a monotonic clock, so changing the system clock does not change it. A running session saves its time every 30 seconds; if the launcher is killed (also by Ctrl+C), at most that much is lost. Two sessions at once are both counted. The data is in `<instance>/rml-playtime`; a clone starts from nothing.
