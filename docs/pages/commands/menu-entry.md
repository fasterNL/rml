# `rml menu-entry`

*Linux and BSD.*

```sh
rml menu-entry
rml menu-entry --remove
```

Adds `rml` to the application menu: writes `rml.desktop` into `$XDG_DATA_HOME/applications` (default `~/.local/share/applications`) and its icon into `icons/hicolor/scalable/apps/rml.svg`. The entry starts the program that ran the command, with [`gui`](gui.md), or with [`tui`](tui.md) in a terminal if the build has no window. A build with neither cannot make it. Run it again after moving the program.

Only an entry that `rml` made is replaced or removed.
