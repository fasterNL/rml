# tui

```sh
rml tui [SCREEN] [options]
rml tui --instances ~/mcinstances
rml tui content --instance-name fun
rml tui --query sodium
```

A full-screen interface for everything `rml` does. It needs a terminal on standard input and output. `rml` without a command still prints the help.

## Options

| Option | Meaning |
| --- | --- |
| `SCREEN` | Screen to open: `library`, `content`, `modrinth`, `versions`, `accounts`, `logs`, `settings`, `commands` |
| `--instance-name`, `--game-path`, `--version-id` | What to select (one of them) |
| `--query TEXT` | Search for this on the screen, by default on Modrinth |
| `--offline` | Do not use the network, also when playing |
| `--no-images` | No icons and other images |
| `--instances`, `--versions`, `--assets`, `--libs`, `--runtime`, `--auth-path` | Directories for this run only; commands and games started from the interface use them too |

A missing `--instances` directory is created after a `y`.

## Screens

| Screen | What it does |
| --- | --- |
| Library (`1`) | Instances, installed versions and game directories. The selected one is what the other screens work on |
| Content (`2`) | Its mods, resource packs, shaders and worlds: switch on and off, remove, [upgrade](resman/mods.md#upgrade), back up and restore |
| Modrinth (`3`) | Search all project types with filters, see details and pictures, install; a modpack becomes a new instance |
| Versions (`4`) | Minecraft versions, mod loaders and Java: install, verify, remove |
| Accounts (`5`) | **Game accounts**: Microsoft and Ely.by, to play with. **Skin site login**: the separate login of the website ely.by, used only for **Skins** |
| Logs (`6`) | `rml-latest.log`, `latest.log`, the newest crash report and the [crash analysis](crash.md) |
| Settings (`7`) | The directories of `paths.json`. Changing one does not move its files |
| Commands (`8`) | A form for every command of `rml`, with all its arguments |

Parts that this build of `rml` does not have are left out.

`~/.minecraft` is listed if it exists; `a` adds other directories. The list is kept in `tui.json` in the configuration directory of `rml`; `d` takes a directory off it and leaves its files alone.

Mods for an instance show their plan first and take a [snapshot](snapshots.md) before changing anything. Changes run one at a time; quitting waits for a running one, and `Ctrl+C` abandons it.

## Commands

A form is filled in for the selection and shows the command line it makes. The output appears in the interface; `Esc` stops the command, `b` leaves it running and `!` shows the output again. What deletes something asks for a `y` first. Commands that ask questions get the normal screen.

Tokens and passwords are not shown. Where a command only takes one as an argument, other programs on the computer can see it while the command runs; the form says so.

## Playing

`p` runs [`rml run`](run.md) on the normal screen; `Ctrl+C` stops the game and `Enter` returns to the interface. `P` plays offline, and `o` opens a form with all options.

Closing the terminal ends the interface with status 129. `SIGTERM` and `SIGHUP` are passed on to a running game.

## Images

Icons, screenshots and skins need a terminal with 24-bit colour. At the start the terminal is asked what it can show, whatever `TERM` says: Kitty, Ghostty, WezTerm, iTerm2 and terminals with Sixel (foot, Konsole and others) show pictures in full resolution, the rest as coloured half blocks. `RML_TUI_GRAPHICS` set to `kitty`, `sixel`, `iterm2` or `blocks` overrides the choice. With `NO_COLOR` there are no colours and no images.

## Keys

`?` lists the keys of every screen, and the last line shows the most useful ones. Everywhere:

| Key | Action |
| --- | --- |
| `1`–`8`, `Tab`, `Shift+Tab` | Switch screen |
| `j`/`k`, arrows, `PgUp`/`PgDn`, `g`/`G` | Move |
| `h`/`l`, left, right | Switch the kind shown |
| `/` | Filter or search |
| `m` | More actions |
| `Esc` | Close, cancel, back |
| `Ctrl+L` | Redraw |
| `q`, `Ctrl+C` | Quit |
