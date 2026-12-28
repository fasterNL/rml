# `rml resman plugins`

Manage the plugins of a Paper, Purpur or Folia server. Available with the `resman-plugins` feature (enabled by default).

```text
rml resman plugins <list|info|enable|disable|toggle|remove|add|upgrade> [OPTIONS]
```

```sh
rml resman plugins list --server my
rml resman plugins info LuckPerms --server my
rml resman plugins disable LuckPerms --server my
rml resman plugins upgrade --server my --check
```

A plugin is given by its name or file name. `--server <NAME>` is one of your own [servers](../server.md). For any other server use `--game-path DIR` (its `plugins` directory), `--dir DIR` (the plugins directory itself) or `--file PATH` (one plugin). `-j, --json` prints JSON.

Name, version and dependencies come from the `plugin.yml` or `paper-plugin.yml` of the file. `disable` adds `.disabled` to its name. `remove` deletes the file; the directory where the plugin keeps its data stays. A running server uses changes after `rml server restart`.

`add <FILE>...` copies `.jar` files into the plugins of `--server <NAME>`, `--game-path` or `--dir`, never replacing one. In `rml tui` it is in the `m` menu of a server on Hosting.

## upgrade

*Also needs the `server` and `modrinth` features.*

```sh
rml resman plugins upgrade --server <NAME> (--all | <FILE>... | --check) [OPTIONS]
```

Upgrades the plugins that Modrinth knows, for the Minecraft version and core of the stopped server. The options except `--downloads`, the plan, the JSON output and the confirmation are those of [mods upgrade](mods.md#upgrade). A failure puts the files back. For Folia only versions made for it are taken.

To install plugins, see [mods and plugins](../server.md#mods-and-plugins).
