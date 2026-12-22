# `rml resman shaders`

Manage shader packs in `<game>/shaderpacks`. Available with the `resman-shaders` feature (enabled by default).

```text
rml resman shaders <list|info|enable|disable|toggle> [OPTIONS]
```

`list` and `info` show local information by default. Pass `--priority modrinth,local` to optionally enrich ZIP information from Modrinth when the `modrinth` feature is enabled. `--skip` omits entries no source resolves.

Common read options: `--game-path DIR`, `--dir DIR`, `--priority SRCS`, `--skip`, and `-j/--json`. `--dir` points directly at the shaderpacks directory. `info` accepts a shader name or `--file PATH`. Toggle commands use `--file PATH` and work with ZIP files or directories.

```sh
rml resman shaders list --game-path ./game --json
rml resman shaders list --dir ./packs --priority modrinth,local
rml resman shaders info --file ./game/shaderpacks/example.zip
rml resman shaders disable --file ./game/shaderpacks/example.zip
```
