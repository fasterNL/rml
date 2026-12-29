# `rml resman shaders`

Manage shader packs in `<game>/shaderpacks`. Available with the `resman-shaders` feature (enabled by default).

```text
rml resman shaders <list|info|add|remove|enable|disable|toggle|upgrade> [OPTIONS]
```

`list` and `info` show local information by default. Pass `--priority modrinth,local` to optionally enrich ZIP information from Modrinth when the `modrinth` feature is enabled. With `--priority modrinth` alone, it is an error if Modrinth does not answer. `--skip` omits entries no source resolves.

Common read options: `--game-path DIR`, `--dir DIR`, `--priority SRCS`, `--skip`, and `-j/--json`. `--dir` points directly at the shaderpacks directory. `info` accepts a shader name or `--file PATH`. Toggle commands use `--file PATH` and work with ZIP files or directories.

```sh
rml resman shaders list --game-path ./game --json
rml resman shaders list --dir ./packs --priority modrinth,local
rml resman shaders info --file ./game/shaderpacks/example.zip
rml resman shaders disable --file ./game/shaderpacks/example.zip
```

## add

```sh
rml resman shaders add <FILE>... [--instance-name NAME]
```

Copies `.zip` files into the instance or directory named by `--instance-name <NAME>`, `--game-path <DIR>` or `--dir <DIR>`. A file that is there already, also a disabled one, is never replaced. `-j` prints what was added and what was not. In `rml tui` it is `a` on Content.

## remove

```sh
rml resman shaders remove --file <PATH>
```

Deletes a `.zip` or `.zip.disabled` shader pack; links and unpacked folders are refused.

## upgrade

*Also needs the `instances` and `modrinth` features.*

```sh
rml resman shaders upgrade <INSTANCE> (--all | <FILE>... | --check) [OPTIONS]
```

Upgrades the shaders of an [instance](../instance.md) that Modrinth knows, for its Minecraft version. The options, the plan, the JSON output and the confirmation are those of [mods upgrade](mods.md#upgrade); `<FILE>...` are names in the `shaderpacks` folder. With an API key shaders that Modrinth does not know are taken from [CurseForge](mods.md#mods-of-curseforge).

```sh
rml resman shaders upgrade fun --check
rml resman shaders upgrade fun --all
rml resman shaders upgrade fun complementary-5.0.zip --yes
```

The new version is for a loader the installed one supports, such as Iris or OptiFine; the mod loader of the instance does not matter. If a file gets another name, the shader you chose stays chosen (`optionsshaders.txt`, `config/iris.properties`, `config/oculus.properties`), and its options in `<pack>.zip.txt` move along unless the new name already has some. Disabled ones stay disabled. Unpacked folders, and files that are not the main file of their version, are kept. Dependencies are not installed, so `--allow-incompatible` changes nothing here.

As with mods, a failure restores the state before, including the settings, and `rml instance rollback <INSTANCE>` undoes a finished upgrade. Close the game first: the upgrade is refused while a game started by `rml` runs in the instance.
