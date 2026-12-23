# mods upgrade

```sh
rml mods upgrade <INSTANCE> (--all | <FILE>... | --check) [OPTIONS]
```

Upgrades the [instance's](instance.md) mods that Modrinth knows, for its Minecraft version and loader. Jars are recognized by their hash, whatever their names.

| Option | Description |
| --- | --- |
| `--all` | Upgrade every mod. |
| `<FILE>...` | Upgrade these jars of the `mods` folder. |
| `--check` | Only print the plan. |
| `-y, --yes` | Do not ask; required without a terminal. |
| `--channel <release\|beta\|alpha>` | Least stable releases to take. Default `release`. |
| `--allow-incompatible` | Proceed despite the problems listed. |
| `-j, --json` | Print the plan and result as JSON. |

```sh
rml mods upgrade fun --check
rml mods upgrade fun --all
rml mods upgrade fun sodium-fabric-0.5.0.jar --yes
```

The plan lists each upgrade (old file and version, new file and version), required dependencies that will be added, jars Modrinth does not know (left alone), mods kept and why, and problems: declared incompatibilities and required dependencies that are missing or disabled. Problems block the upgrade unless `--allow-incompatible` is given.

Disabled mods stay disabled, and nothing is ever downgraded. Every file is downloaded and verified first; then an [automatic snapshot](snapshots.md) is taken and the files are swapped. A failure restores the snapshot, and `rml instance rollback <INSTANCE>` undoes a finished upgrade. An existing `rml-mods.lock.json` is kept up to date.

A dependency you installed from somewhere other than Modrinth is not recognized and would be added again: check the plan.
