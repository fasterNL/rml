# tui

```sh
rml tui [SCREEN] [options]
rml tui --instances ~/mcinstances
rml tui content --instance-name fun
rml tui --query sodium
```

A full-screen interface for everything `rml` does. It needs a terminal on standard input and output. `rml` without a command still prints the help.

The command is in the release files `rml-tui` and `rml-all`, and in a build with the feature `tui`, which is off by default:

```sh
cargo build --release --features tui
```

## Options

| Option | Meaning |
| --- | --- |
| `SCREEN` | Screen to open: `library`, `content`, `modrinth`, `versions`, `accounts`, `logs`, `settings`, `commands`, `hosting` |
| `--instance-name`, `--game-path`, `--version-id` | What to select (one of them) |
| `--query TEXT` | Search for this on the screen, by default on Modrinth |
| `--offline` | Do not use the network, also when playing |
| `--no-images` | No icons and other images |
| `--instances`, `--versions`, `--assets`, `--libs`, `--runtime`, `--auth-path`, `--servers` | Directories for this run only; commands and games started from the interface use them too |

A missing `--instances` directory is created after a `y`.

## Screens

| Screen | What it does |
| --- | --- |
| Library (`1`) | Instances, installed versions and game directories. The selected one is what the other screens work on. For an instance, `m` also renames it. For an instance made from a modpack, `m` upgrades it to another version or repairs it (see [instances](instance.md)): the plan is printed in the terminal inside the interface, which asks there. **Unfinished** in its details means that files for a browser are missing |
| Content (`2`) | Its mods, resource packs, shaders, worlds, [servers](resman/servers.md#in-rml-tui) and [screenshots](resman/screenshots.md#in-rml-tui): switch on and off, remove, add from disk (`a`), upgrade (`u`; the plan is shown first) [mods](resman/mods.md#upgrade), [resource packs](resman/resourcepacks.md#upgrade) and [shaders](resman/shaders.md#upgrade) of an instance, back up and restore, import a world, make a server of one, join, view |
| Modrinth (`3`) | Search all project types with filters (`f`; `x` drops them all, and once more fits them to the selection; a Quilt instance gets `quilt` and `fabric`), see details and pictures, install; a modpack becomes a new instance. Opened from a server on Hosting, it searches and installs for that server. `c` searches CurseForge instead, and Modrinth again; it needs [an API key](curseforge.md#the-api-key). In a plan with [files for a browser](curseforge.md#files-for-a-browser) `D` looks for them in the downloads folder |
| Versions (`4`) | Minecraft versions, mod loaders (Fabric, Quilt, NeoForge, Forge) and Java: install, verify, remove |
| Accounts (`5`) | **Game accounts**: Microsoft and Ely.by, to play with, and offline names; `s` makes the selected one the default of launches that name none, `S` clears the default, `o` adds an offline name, `u` uses the account for the instance, `d` removes it. An account marked `not encrypted` is saved in an [open file](profiles.md#encryption). **Skin site login**: the separate login of the website ely.by, used only for **Skins**; it shows the skin you wear, as does `w` on **Skins**. There `f` searches by tag, kind, colour, model or uploader and lists what it finds, `Esc` ends the search, and `v` shows the skin with or without its outer layer |
| Logs (`6`) | `rml-latest.log`, `latest.log`, the newest crash report and the [crash analysis](crash.md) |
| Settings (`7`) | The directories of `paths.json`, offline mode, images, the [Discord activity](discord.md#in-rml-tui), launcher themes and background effects; what each data directory takes is counted in the background and stops when the screen is left |
| Commands (`8`) | A form for every command of `rml`, with all its arguments |
| Hosting (`9`) | [Your own servers](server.md#in-rml-tui): create, start and stop, console, players, settings, mods or plugins, backups, data packs, join |

Parts that this build of `rml` does not have are left out.

`~/.minecraft` is listed if it exists; `a` adds other directories. The list is kept in `tui.json` in the configuration directory of `rml`; `d` takes a directory off it and leaves its files alone.

`rml init` installs sample themes into `rml/themes` in the configuration directory. Each JSON file can define every UI role independently: tabs, brand, hints, components, panel titles and borders, selection, background effects, status colors and more. A file with one `color` field makes a monochrome theme. Add or edit files in that folder to make themes; Settings has a dedicated **Launcher theme** row. Enter opens the theme list, moving through it previews each theme immediately, Enter applies and saves the preview, and Esc discards it. Use `C` to switch themes for the current session.

Select **Background effect** in Settings to choose Stars, Ender rain, Fireflies, Snow or Off. Move through the options to preview them. Enter applies and saves the choice, and Esc closes the preview. Use `B` to toggle the background for the current session.

The active theme and background effect are stored in `tui.json`.

`Enter` on **Offline mode** or **Icons and images** switches it, and `tui.json` keeps it for later sessions. `--offline` and `--no-images` win for one run.

```json
{
  "theme": "Ocean",
  "background_effect": "ender-rain",
  "directories": []
}
```

For a multicolour theme, put per-role colors in a file such as `rml/themes/neon.json`:

```json
{
  "name": "Neon",
  "roles": {
    "tabs": "#ff5d8f",
    "brand": "#ffd166",
    "hints": "#4ecdc4",
    "components": "#9b5de5",
    "panel_title": "#00bbf9",
    "panel_border": "#526a9e",
    "selection": "#f15bb5",
    "background_effects": "#fee440",
    "accent": "#ff9d5c",
    "info": "#4cc9f0",
    "warning": "#f4a261",
    "error": "#ef476f",
    "success": "#80ed99",
    "special": "#e879f9",
    "quiet": "#a7b0c0"
  }
}
```

Custom colours are converted to the nearest terminal colour when 24-bit colour is unavailable.

`i` on a project lists its versions for the selected instance or directory, with the newest release selected; `Enter` installs the chosen one. If another version of the mod is installed, it is replaced, also by an older one.

`d` on a project or one of its versions lists what it needs: required, optional and incompatible projects. `Space` chooses some, `o` all optional ones that are missing, and `i` installs them together.

Mods for an instance show their plan first and take a [snapshot](snapshots.md) before changing anything. Changes run one at a time; quitting waits for a running one, and `Ctrl+C` abandons it.

## Commands

A form is filled in for the selection and shows the command line it makes. The output appears in the interface; `Esc` stops the command, `b` leaves it running and `!` shows the output again. Colours are kept. What deletes something asks for a `y` first. Commands that ask questions get a [terminal](#playing) inside the interface.

The library lists your instances first, those started most often lately on top, then game directories and installed versions, which play in `~/.minecraft`.

`i` in the library shows everything about the selection: account, time played, number of mods, packs, shaders, screenshots and crashes, worlds, size and settings.

`n` makes an instance, with every option of [`rml instance create`](instance.md#create).

[Your own servers](server.md#in-rml-tui) have a screen of their own, and their commands have forms here too: `server create` and `server console` open in a terminal. A server goes on when the interface is closed.

Beside the arguments is what the active one means and what it can be: Minecraft and loader versions, saved accounts, Java, memory, worlds, files and directories, tags of ely.by and whatever else the shell would complete. Typing narrows the list; `Tab` and `Shift+Tab` choose from it, and after the last one comes what was typed. Choosing an Ely.by account also turns `--ely` on.

`e` on an instance opens its settings as they are now. Change what you need: only that is saved. An emptied field goes back to the default.

The icon field of the create and edit forms lists the icons: `Tab` and `Shift+Tab` choose, typing filters. A preview is shown where the terminal can show pictures and there is room. Emptying the field when editing removes the chosen icon.

Tokens and passwords are not shown. Where a command only takes one as an argument, other programs on the computer can see it while the command runs; the form says so.

## Playing

`p` runs [`rml run`](run.md) in a terminal inside the interface. Logins and commands that ask questions use it too. Everything typed goes to the program: `Ctrl+C` stops it, `Esc` leaves it running behind the other screens and `!` shows it again, `PgUp` and `PgDn` scroll. Leaving the interface stops the game, after a question. On Windows the program gets the whole screen instead, and `Enter` returns to the interface. `P` plays offline, and `o` opens a form with all options.

Closing the terminal ends the interface with status 129. `SIGTERM` and `SIGHUP` are passed on to a running game.

## Images

Icons, screenshots and skins need a terminal with 24-bit colour. Small pictures in lists, such as the icons of instances, need a terminal with the Kitty protocol. At the start the terminal is asked what it can show, whatever `TERM` says: Kitty, Ghostty, WezTerm, iTerm2 and terminals with Sixel (foot, Konsole and others) show pictures in full resolution, the rest as coloured half blocks. `RML_TUI_GRAPHICS` set to `kitty`, `sixel`, `iterm2` or `blocks` overrides the choice. With `NO_COLOR` there are no colours and no images.

## Keys

`?` lists the keys of every screen, and the last line shows the most useful ones. Everywhere:

| Key | Action |
| --- | --- |
| `1`–`9`, `Tab`, `Shift+Tab` | Switch screen |
| `j`/`k`, arrows, `PgUp`/`PgDn`, `g`/`G` | Move |
| `h`/`l`, left, right | Switch the kind shown |
| `/` | Filter or search |
| `m` | More actions |
| `Esc` | Close, cancel, back |
| `Ctrl+L` | Redraw |
| `q`, `Ctrl+C` | Quit |
| `C` | Quick switch the launcher theme |
| `B` | Toggle animated background effects |
