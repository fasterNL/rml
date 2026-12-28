# `rml resman mods`

Inspect and toggle locally installed mods.

*Available when `rml` is built with the `resman-mods` feature (enabled by default); `upgrade` also needs `instances` and `modrinth`.*

```sh
rml resman mods <COMMAND>
```

| Command | Purpose |
|---|---|
| `list` | List installed mods. |
| `info` | Show info for one mod. |
| `lock create` / `lock verify` | Save or compare a snapshot of installed mod hashes. |
| `enable` | Enable a mod (remove the `.disabled` suffix). |
| `disable` | Disable a mod (append the `.disabled` suffix). |
| `toggle` | Toggle a mod's enabled state. |
| `upgrade` | Upgrade the mods of an [instance](#upgrade) from Modrinth and [CurseForge](#mods-of-curseforge). |

Backed by `rmlib::extra::resman::mods`.

## add

```sh
rml resman mods add <FILE>... [--instance-name NAME]
```

Copies `.jar` files into the instance or directory named by `--instance-name <NAME>`, `--game-path <DIR>` or `--dir <DIR>`, or `--server <NAME>`. A file that is there already, also a disabled one, is never replaced. `-j` prints what was added and what was not. In `rml tui` it is `a` on Content.

## upgrade

```sh
rml resman mods upgrade <INSTANCE> (--all | <FILE>... | --check) [OPTIONS]
```

Upgrades the [instance's](../instance.md) mods that Modrinth knows, for its Minecraft version and loader. Jars are recognized by their hash, whatever their names. A Quilt instance takes Quilt and Fabric builds, preferring the Quilt build of a release.

| Option | Description |
| --- | --- |
| `--all` | Upgrade every mod. |
| `<FILE>...` | Upgrade these jars of the `mods` folder. |
| `--check` | Only print the plan. |
| `-y, --yes` | Do not ask; required without a terminal. |
| `--channel <release\|beta\|alpha>` | Least stable releases to take. Default `release`. |
| `--allow-incompatible` | Proceed despite the problems listed. |
| `--downloads[=DIR]` | Take [files for a browser](#mods-of-curseforge) from this folder. Not with `--server`. |
| `-j, --json` | Print the plan and result as JSON. |

```sh
rml resman mods upgrade fun --check
rml resman mods upgrade fun --all
rml resman mods upgrade fun sodium-fabric-0.5.0.jar --yes
```

The plan lists each upgrade (old file and version, new file and version), required dependencies that will be added, jars Modrinth does not know (left alone), mods kept and why, and problems: declared incompatibilities and required dependencies that are missing or disabled. Problems block the upgrade unless `--allow-incompatible` is given.

Which versions the mods accept is only written in their files, so it is checked after the download and before anything is changed:

```text
  problem  sodium-extra-fabric-0.9.5+mc26.2.jar requires sodium 0.9.2+mc26.2, not 0.9.4+mc26.2
error: blocked by the problems above; --allow-incompatible overrides
```

Upgrade `sodium-extra` too, or leave `sodium` at its version.

Disabled mods stay disabled, and nothing is ever downgraded. Every file is downloaded and verified first; then an [automatic snapshot](../snapshots.md) is taken and the files are swapped. A failure restores the snapshot, and `rml instance rollback <INSTANCE>` undoes a finished upgrade. An existing `rml-mods.lock.json` is kept up to date.

A dependency you installed from somewhere other than Modrinth is not recognized and would be added again: check the plan.

### Mods of CurseForge

With [an API key](../curseforge.md#the-api-key) `rml` also asks CurseForge, but only about the mods that Modrinth does not know. The plan then names the site of each file:

```text
  upgrade  some-mod-1.1.jar (1.1) -> some-mod-1.2.jar (some-mod-1.2) from CurseForge
  browser  Other Mod (other-3.jar): https://www.curseforge.com/minecraft/mc-mods/other-mod/files/1234567
```

A `browser` line is a new file that [only a browser may download](../curseforge.md#files-for-a-browser). Your old one stays until you download it and repeat the command with `--downloads[=DIR]`. If CurseForge does not answer, the plan says so and the mods of Modrinth are upgraded all the same. In the JSON output `source` is `modrinth` or `curseforge`, and `blocked` lists the files for a browser.

## Managing one file

```sh
rml resman mods update --file <FILE> --game-version <VERSION> [--loader <LOADER>] [--check]
rml resman mods remove --file <FILE>
```

`update` looks for a release on Modrinth that fits the Minecraft version and loader and installs it; `--check` only says whether there is one. For a whole instance use [`upgrade`](#upgrade). `remove` deletes the file. With `--server <NAME>` it takes the id or file name of a mod of your server instead of `--file`.

## Mod lock snapshot

```sh
rml resman mods lock create [--game-path DIR | --dir DIR] [--lock-file PATH]
rml resman mods lock verify [--game-path DIR | --dir DIR] [--lock-file PATH]
```

`create` records each mod filename, enabled state and SHA-1, plus parsed ID/version when available. The default lock path is `<mods-dir>/rml-mods.lock.json`. `verify` reports missing, changed and extra JARs and exits with status `1` when the directory differs.

## `rml resman mods list`

```sh
rml resman mods list [OPTIONS]
```

| Option | Meaning |
|---|---|
| `--game-path <DIR>` | Game directory; mods are read from `<DIR>/mods`. |
| `--dir <DIR>` | Explicit mods directory (overrides `--game-path`). |
| `--server <NAME>` | The mods of one of your own [servers](../server.md#mods-and-plugins). Also for `info`, `enable`, `disable`, `toggle`, `remove` and `upgrade`. |
| `--file <PATH>` | Operate on a single mod JAR instead of a directory. |
| `--priority <SRCS>` | Comma-separated info sources: `local`, `modrinth`, `modrinth,local`. Default `local`. |
| `--skip` | Skip mods that no source could resolve. Conflicts with `--fallback-fields`. |
| `--fallback-fields <FIELDS>` | When no source resolves a mod, fill only these fields from the local JAR. |
| `--fields <FIELDS>` | Comma-separated field list, or `all` (default: `id,name,version,loader,minecraft,enabled`). |
| `--format <FMT>` | `table` (default), `json`, `plain`. |
| `-j`, `--json` | Print raw JSON (overrides `--format`). |

Fields: `id`, `name`, `version`, `description`, `authors`, `license`, `minecraft`, `dependencies`, `icon`, `path`, `enabled`, `loader`, `filename`, `size`, `fabric_api`.

```sh
rml resman mods list --game-path ./game
rml resman mods list --game-path ./game --fields id,name,version --format table
rml resman mods list --game-path ./game --priority modrinth,local
rml resman mods list --game-path ./game --priority modrinth --skip
rml resman mods list --game-path ./game --priority modrinth --fallback-fields icon,description
```

### Priority and fallback

`--priority` controls where mod metadata comes from:

- `local` — read the JAR manifest (`META-INF/neoforge.mods.toml` / `META-INF/mods.toml` / `fabric.mod.json` / `quilt.mod.json` / `mcmod.info`).
- `modrinth` — look the JAR up by SHA-1 in the Modrinth API (requires the `modrinth` feature).

Sources are tried in order; the first that resolves a mod wins. **With `modrinth,local`, empty fields from Modrinth are filled from the local JAR.** With `--priority modrinth` alone, nothing is filled from the local JAR and, if Modrinth has no match, the local JAR is not consulted. If Modrinth does not answer, that is an error.

Modrinth resolves by the JAR's SHA-1 (`/version_file/{hash}`), so `version`, `loader` and `minecraft` come from the exact version, not from the whole project.

When no source resolves a mod:

| Flags | Behaviour |
|---|---|
| *(none)* | Placeholder entry: file name, path, size, enabled; other fields empty. |
| `--skip` | The entry is dropped. |
| `--fallback-fields icon,description` | Those fields come from the local JAR, the rest stay empty. |

## `rml resman mods info`

```sh
rml resman mods info [ID] [OPTIONS]
rml resman mods info --file <PATH> [OPTIONS]
```

`ID` is matched against `ModInfo::id`. With `--file`, the path is used directly and `ID` is ignored.

Same options as `list` (`--game-path`, `--dir`, `--file`, `--priority`, `--skip`, `--fallback-fields`, `--fields`, `--format`, `-j`); `--format` defaults to `plain`, `--fields` defaults to all fields (there is no default subset for a single mod).

```sh
rml resman mods info sodium --game-path ./game
rml resman mods info --file ./game/mods/sodium.jar
```

## `rml resman mods enable` / `disable` / `toggle`

```sh
rml resman mods enable <ID> [OPTIONS]
rml resman mods disable <ID> [OPTIONS]
rml resman mods toggle <ID> [OPTIONS]
```

Disabling appends `.disabled` to the file name; enabling removes it; toggling flips the current state. All three accept `--file <PATH>` in place of an `ID`.

Options: `--game-path`, `--dir`, `--file`, `-j`.

With `-j`, the result is:

```json
{ "path": "./game/mods/sodium.jar.disabled", "enabled": false }
```

```sh
rml resman mods disable sodium --game-path ./game
rml resman mods enable  sodium --game-path ./game -j
rml resman mods toggle  --file ./game/mods/sodium.jar
```

## See also

- [resman::resourcepacks](resourcepacks.md) — the resource-pack side.
- [Run](../run.md) — launching the game.
