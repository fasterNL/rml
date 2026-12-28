# `rml curseforge`

Search [CurseForge](https://www.curseforge.com/minecraft), look at its projects and install from it. Its modpacks are installed with [`rml instance install`](instance.md#modpacks-of-curseforge), and [`rml resman mods upgrade`](resman/mods.md#mods-of-curseforge) upgrades its mods.

*Available when `rml` is built with the `curseforge` feature (enabled by default).*

```sh
rml curseforge [-j] <COMMAND>
```

`-j, --json` prints raw JSON and can be given before or after the command.

## The API key

CurseForge answers only with an API key. A release of `rml` can have one built in. To use your own, get it at [console.curseforge.com](https://console.curseforge.com) and put it into the variable `CURSEFORGE_API_KEY`, which wins over the built-in one:

```sh
# Linux, macOS
export CURSEFORGE_API_KEY='$2a$10$…'
```

```powershell
# PowerShell
$env:CURSEFORGE_API_KEY = '$2a$10$…'
```

Keep the single quotes: a key contains `$`, which the shell would replace otherwise.

The key is not an option of any command, because every program can read the options of the others. `rml` does not store or print it, sends it only to CurseForge, and does not pass it on to the game or to servers.

Without a key the commands on this page say how to get one. Everything else works without it.

## Commands

| Command | Purpose |
|---|---|
| `search [QUERY]` | Search projects with filters and pages |
| `project <ID_OR_SLUG>` | One project; `--description` adds the whole description |
| `files <ID_OR_SLUG>` | Its files, newest first |
| `file <ID_OR_SLUG> <FILE>` | One file with its dependencies and changes |
| `identify <PATH>...` | Which projects files on this computer are from; the exit code is 1 if one is unknown |
| `categories [-t TYPE]` | Numbers and names of the categories for `search` |
| `install <ID_OR_SLUG>...` | Install the newest files that fit |

`ID_OR_SLUG` is the number of a project or the name in its address: `jei` in `curseforge.com/minecraft/mc-mods/jei`. Projects of different types can share a name. A mod wins then; `-t, --type` names another type.

## search

| Option | Meaning |
|---|---|
| `-t, --type <TYPE>` | `mod`, `modpack`, `resourcepack`, `shader`, `datapack`, `world`, `plugin` |
| `--game-version <VER>` | Minecraft version, up to 4 times |
| `--loader <LOADER>` | Mod loader, repeatable. Needs `--game-version` |
| `--category <NUMBER>` | Category, repeatable |
| `-i, --index <INDEX>` | `relevance`, `popularity`, `downloads`, `updated`, `newest`, `rating`, `name`, `author` |
| `-p, --page <N>` | Page, from 1 |
| `-c, --limit <N>` | Items per page, `1..=50` (default `20`) |

```sh
rml curseforge search sodium -t mod --game-version 1.21.1 --loader fabric -i downloads
```

CurseForge shows only the first 10,000 results.

## files

`--game-version` and `--loader` leave only what fits, `--version-type release` or `beta` only stable enough files, and `-c, --limit` tells how many to show (default `20`). Only the loaders given count: for Quilt pass `--loader quilt --loader fabric`.

## install

```sh
rml curseforge install <ID_OR_SLUG>... --instance <NAME> [-y]
rml curseforge install <ID_OR_SLUG>... --game-path <DIR> [OPTIONS]
```

With `--instance` mods go into an [instance](instance.md) with the dependencies that it lacks. The plan is shown first and has to be confirmed, or pass `-y, --yes`. An [automatic snapshot](snapshots.md) undoes it.

| Option | Meaning |
|---|---|
| `--instance <NAME>` | Install mods into this instance |
| `-y, --yes`, `--allow-incompatible` | With `--instance`: do not ask; go on despite problems |
| `--file <NUMBER>` | This file instead of the newest, for one project. It also replaces another version in an instance |
| `--game-path <DIR>` | Game directory: `mods`, `resourcepacks` or `shaderpacks` in it, by the type |
| `--install-dir <DIR>` | Exactly this directory. Data packs, worlds, plugins and modpacks need it |
| `--game-version <VER>`, `--loader <LOADER>`, `--version-type <TYPE>` | What the file has to fit. `--loader quilt` also takes Fabric files, if the release has none for Quilt |
| `--deps` | Also install required dependencies |
| `--overwrite` | Replace files with the same name |
| `--downloads[=DIR]` | Take [files for a browser](#files-for-a-browser) from this folder |

## Files for a browser

Some authors do not let launchers download their projects. `rml` does not work around that. It installs the rest and lists the pages of these files:

```text
!Warn: only a browser may download these files:
  browser  Some Mod (some-mod-1.2.jar): https://www.curseforge.com/minecraft/mc-mods/some-mod/files/1234567
get them from these pages, then repeat the command with --downloads
```

With `--downloads` the command looks into the downloads folder of the system, or into another one: `--downloads=DIR`. It finds the files by size and SHA-1, whatever the browser called them, and copies them. It does not look into subfolders and does not change or delete anything there. Without the option the folder is not read.

`rml instance install`, `upgrade` and `repair` and the upgrades of mods, resource packs and shaders have the same option. A modpack can be for a browser itself: then nothing is changed, and `rml` prints its page and the command to run next. Your own servers take only from Modrinth, so their upgrades do not have it.
