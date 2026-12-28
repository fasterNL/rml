# Export and import

## export

```sh
rml instance export <NAME> [-o FILE.mrpack] [--version V] [--include PATH...]
```

Writes the instance as a Modrinth modpack that `rml instance install` and other launchers open.

| Option | Description |
| --- | --- |
| `-o, --output <FILE.mrpack>` | Where to write; an existing file is replaced. Without it the pack is `<NAME>.mrpack` in the current directory, and an existing file is not touched. |
| `--version <V>` | Version of the pack. Default: the version of the pack the instance came from, else `1.0.0`. |
| `--include <PATH...>` | More files or directories, relative to the instance, such as `servers.dat`. |

The pack holds `mods`, `config`, `defaultconfigs`, `resourcepacks`, `shaderpacks`, `kubejs`, `scripts` and `options*.txt`. Jars in `mods` that Modrinth knows are listed with their address and hashes; everything else is stored in the pack. A disabled mod stays disabled (`.jar.disabled`). Listing needs the network.

The copy of the game options in the pack leaves out `lastServer` (the address of the last server) and `soundDevice` (the name of your audio hardware). The files of the instance are not changed. Mod settings in `config` are stored as they are: look through them before you share a pack.

Worlds, logs, screenshots, crash reports, snapshots, world backups, account files, tokens and `rml.json` are never exported, also not with `--include`. Links are not followed; `export` names what it left out. Settings files of mods are copied as they are: check that none holds something private before you share a pack.

The game and loader versions are written exactly. An instance with a `latest` loader has to be played once first, and a custom game version cannot be exported.

## import

```sh
rml instance import <PATH> [--name <NAME>]
```

Creates an instance from a Prism Launcher or MultiMC instance: its directory (the one with `instance.cfg`) or an exported zip. The source is only read.

Taken over: the Minecraft version, Fabric, Quilt, NeoForge or Forge, the contents of `.minecraft` (or `minecraft`), memory, JVM arguments and window size.

An instance with another loader, jar mods or a customised component is refused before anything is copied, and a failed import leaves nothing behind.

Commands (pre-launch, wrapper, post-exit), environment variables, the Java path and JVM arguments that run a command or load code (`-javaagent`, `-agentpath`, `-XX:OnError`, …) are **not** imported; each is reported. Set what you trust with [`instance edit`](instance.md#edit). Links that lead outside the instance and archive entries with absolute paths are skipped with a warning. A damaged `instance.cfg` is reported by name; what it does not say gets the default.

Mods are programs: import only instances you trust.
