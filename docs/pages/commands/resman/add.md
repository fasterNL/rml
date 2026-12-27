# `rml resman add`

Add files to where they belong, told by what is in them.

```sh
rml resman add <FILE>... [--instance-name NAME | --game-path DIR | --server NAME] [-j]
```

The target is chosen as for the other `resman` commands: without an option the current directory if it has an instance `rml.json`, else `~/.minecraft`.

| File | Goes to |
| --- | --- |
| Mod | `mods/` of the game directory or of a server that loads mods |
| Plugin | `plugins/` of a server that loads plugins |
| Resource pack, shader pack | `resourcepacks/`, `shaderpacks/` of the game directory |
| World (folder or zip) | `saves/`, numbered if the name is taken. For a server use [`server world import`](../server.md#world-import) |
| Data pack (zip) | the world of a server |

An existing file is never replaced. A file that is none of these, does not fit the target, or could be two things is left alone and said so; the other files are still added. The command then exits with status `1`.
