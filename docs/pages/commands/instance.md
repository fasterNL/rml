# instance

```sh
rml instance <create|list|show|edit|clone|rename|delete|check-upgrades|install|import|export|shortcut|playtime|snapshot|snapshots|snapshot-delete|rollback>
```

Instances live in `instances_path` (default `~/rml/instances/<NAME>`). The directory is the game directory: worlds, mods and `rml.json` with the settings are inside. Versions, assets, libraries and Java are shared.

## create

```sh
rml instance create <NAME> --version <VERSION> [OPTIONS]
```

| Option | Description |
| --- | --- |
| `--version <VERSION>` | Minecraft version (required). |
| `--icon <NAME>` | Icon of the instance, see [icon](#icon). |
| `--fabric [LOADER]` | Use Fabric. Without a value, the latest loader at the first launch. |
| `--quilt [LOADER]` | Use Quilt, which also runs most Fabric mods. Without a value, the latest loader that is not a beta at the first launch. |
| `--neoforge [VERSION]` | Use NeoForge. Without a value, the latest release at the first launch. |
| `--forge [VERSION]` | Use Forge, for Minecraft 1.6 and newer. Without a value, the latest release at the first launch. |
| `-r, --ram <RAM>` | Memory for the JVM. Default `4G`. |
| `--java <RUNTIME_OR_PATH>` | Java to use instead of the one matching the version. |
| `-p, --profile <NAME>` | Play with a saved account profile (conflicts with `-u`). |
| `-u, --username <NAME>` | Offline nickname. Default `MusPlayer`. |
| `-e, --ely` | Use Ely.by. |
| `--jvm-args`, `--game-args` | Additional arguments, [quoted](run.md) as for `run`. |
| `--backup-worlds [KEEP]` | [Back up worlds](resman/worlds.md#before-every-launch) before every launch. |
| `--wrapper <COMMAND>` | [Command to start Java with](run.md#wrapper-and-environment). |
| `--env <KEY=VALUE>` | Variable for the game; may be repeated. |
| `--window <WIDTHxHEIGHT>` | Window size, e.g. `1280x720`. |
| `-b, --betafix` | Betacraft / ely.by fix for pre-1.6 versions. |
| `-s, --spawn-path <DIR>` | Directory the game is started from. Default: the instance. |
| `--versions`, `--assets`, `--libs`, `--auth-path <DIR>` | Directories to use instead of the configured ones. |

Relative directories start at the instance.

A name cannot contain `/ \ : < > " | ? *` or `..`, start with a dot, dash or space, end with a dot or space, or be reserved by Windows. `Fun` and `fun` are the same name.

## list, show

```sh
rml instance list [-j]
rml instance show <NAME> [-j]
```

`-j, --json` prints JSON. Played instances also show their [playtime](shortcuts.md#playtime). The chosen icon is shown as `config.icon` when set.

## edit

```sh
rml instance edit <NAME> [OPTIONS]
```

Takes the options of `create` (`--version` is optional) and `--unset <FIELD,...>`, where a field is one of `ram`, `java`, `profile`, `username`, `ely`, `jvm-args`, `game-args`, `loader`, `backup-worlds`, `wrapper`, `env`, `window`, `betafix`, `spawn-path`, `versions`, `assets`, `libs`, `auth-path`, `icon`. `--env` adds to the stored variables, and `--wrapper ""` removes the wrapper. An instance has one mod loader: a new one takes the place of the other. Changing the version of a NeoForge or Forge instance selects the latest NeoForge or Forge for the new version.

## icon

```sh
rml instance create fun --version 1.21.1 --icon sword
rml instance edit fun --icon grass
rml instance edit fun --unset icon
```

`--icon <NAME>` chooses one of the icons in the `icons` directory of the configuration (see [`rml init`](../getting-started/init.md#icons)). An unknown name is an error: nothing is created or saved.

The icon shown is, in this order: the chosen icon, else `icon.png` in the instance directory, else `unknown`. If none exists, there is no picture. The choice is stored as `icon` in `rml.json`.

The [shortcut](shortcuts.md#shortcut) of the instance gets the icon shown. An existing shortcut is refreshed when the icon changes. On Windows shortcuts show the icon of `rml.exe` instead.

## rename

```sh
rml instance rename <OLD> <NEW>
```

The instance moves with its worlds, snapshots and playtime; paths of its settings that lead into it and its shortcuts follow. A running game and a taken name are refused.

## clone, delete

```sh
rml instance clone <SRC> <DST>
rml instance delete <NAME> [-y]
```

`clone` copies everything, worlds included; symbolic links stay links. `delete` asks for confirmation; without a terminal pass `-y, --yes`. Links inside the instance are removed, their targets are not touched, and a directory without `rml.json` is never deleted.

## install

```sh
rml instance install <FILE.mrpack> [--name <NAME>]
rml instance install <MODPACK> [--name <NAME>] [--version <V> | --channel <release|beta|alpha>]
```

Creates an instance from a Modrinth modpack, a file or one from [modrinth.com](https://modrinth.com/modpacks) by the name in its address:

```sh
rml instance install fabulously-optimized
rml instance install fabulously-optimized --version 14.2.0
```

Without `--version` the newest release is taken; `--channel beta` and `--channel alpha` also take less stable versions. If several versions share the number given with `--version`, for example one for each loader, `rml` lists them: name one by its id. The instance gets the pack's Minecraft version and loader, its mods, then `overrides` and `client-overrides`. The name defaults to the pack name. A pack for a loader that `rml` does not have is refused before anything is downloaded, and a failed installation leaves no instance behind. An `rml.json` inside the pack is ignored.

A modpack can contain any mod: install packs only from sources you trust.

### Modpacks of CurseForge

```sh
rml instance install <FILE.zip> [--name <NAME>] [--downloads[=DIR]]
rml instance install --curseforge <MODPACK> [--name <NAME>] [--version <V> | --channel <release|beta|alpha>] [--downloads[=DIR]]
```

The same for a `.zip` from [curseforge.com](https://www.curseforge.com/minecraft/search?class=modpacks), a file or one by the name in its address. Both need [an API key](curseforge.md#the-api-key): the `.zip` names its mods only by numbers. `--version` takes the name or the number of a file. Optional mods are installed disabled: [turn on](resman/mods.md) those you want.

Some mods can be [for a browser only](curseforge.md#files-for-a-browser). The instance is made without them, and `rml` lists their pages. Until they are there it is marked as unfinished in `instance list` and `instance show`, and `rml run` warns about it. Download the files, then finish the instance:

```sh
rml instance repair fun --downloads
```

What is still missing is listed again, and the exit code is 1.

## upgrade, repair

```sh
rml instance upgrade <NAME> [--version <V> | --channel <release|beta|alpha>] [--take <PATH>] [--no-world-backup] [--downloads[=DIR]] [--check] [-y]
rml instance upgrade <NAME> <FILE> [--take <PATH>] [--no-world-backup] [--downloads[=DIR]] [--check] [-y]
rml instance repair <NAME> [PATH...] [--pack <FILE>] [--downloads[=DIR]] [--check] [-y]
```

`upgrade` brings an instance made with `install` to another version of its modpack. It prints what would change and asks for confirmation; without a terminal pass `-y, --yes`. `--check` only prints it.

Without a file the newest version for the same Minecraft and loader is taken from the site of the pack, Modrinth or CurseForge. If the newest one of all is for a later Minecraft, `rml` says so and leaves it to you: `--version <V>` takes any version of the pack, also an older one. A pack that the site does not know needs the file.

```text
Fun 1.0 -> Fun 2.0
Minecraft 1.21.1 -> 1.21.4
  replace  mods/sodium-0.5.jar -> mods/sodium-0.6.jar
  add      mods/lithium-0.14.jar
  remove   mods/old.jar
  kept     config/sodium.json: changed in the instance
to download: 2.1 MiB
```

- Settings that you changed and files that you deleted stay so. `--take <PATH>` takes one from the pack all the same and can be repeated.
- A disabled mod is replaced and stays disabled, and an optional one that was left out stays out.
- Mods of your own are left alone. If the pack has the same mod, its version takes the place of yours.
- Worlds that changed are backed up first, and the two newest of these backups are kept, see [worlds](resman/worlds.md). `--no-world-backup` turns that off. Minecraft cannot open a world again in an older version, so keep the backups until you know that all is well.
- [`rollback`](snapshots.md) undoes an upgrade, except for the worlds.

In the printed plan, `(yours: …)` after a `replace` or `remove` line says that your file is lost and why: `changed in the instance`, or `another version, put back to that of the pack` for a mod you installed in another version. `rml instance rollback` brings them back.

`repair` downloads the files of the pack that are missing. Files that differ from the pack are only listed: name those that should be replaced. Files that were inside the pack, such as settings and scripts, need the `.mrpack` or `.zip` that the instance was made from, given with `--pack`. After an installation by name, download that version from the page of the modpack.

Close the game first. Instances made by rml 0.17 or older have no list of their files: create them again from the `.mrpack`.

## check-upgrades

```sh
rml instance check-upgrades [--kind mods|resourcepacks|shaders] [--channel release|beta|alpha] [--downloads[=DIR]] [-j]
```

Shows for every instance what an upgrade would change, and changes nothing. An instance that cannot be checked, such as one without a mod loader, shows its error. The exit code is 1 if one could not be checked for another reason, such as a broken `rml.json` or no network. In `rml tui` it is in the `m` menu of the library.

## import and install: --check

`rml instance import <PATH> --check` and `rml instance install <MODPACK> --check` show the name, Minecraft, loader, files and what would be left out, and write and download nothing. Only the file of a modpack given by its name is downloaded, and deleted again. `-j` with it prints JSON. In `rml tui` they are options of both forms.

## import, export, shortcut, playtime

See [export and import](modpacks.md) and [shortcuts and playtime](shortcuts.md).

## snapshot, rollback

See [snapshots and rollback](snapshots.md) and the upgrades of [mods](resman/mods.md#upgrade), [resource packs](resman/resourcepacks.md#upgrade) and [shaders](resman/shaders.md#upgrade).
