# Snapshots and rollback

```sh
rml instance snapshot <NAME> [-m <MESSAGE>]
rml instance snapshots <NAME> [-j]
rml instance rollback <NAME> [ID] [-y]
rml instance snapshot-delete <NAME> <ID>
```

A snapshot saves the mods (disabled ones too), `config`, `resourcepacks`, `shaderpacks`, `defaultconfigs`, `kubejs`, `scripts`, `options*.txt`, `rml.json` and the other files of the modpack of an [instance](instance.md). It never saves worlds, logs, screenshots or account tokens.

```sh
rml instance snapshot fun -m "before adding mods"
rml instance snapshots fun        # id, date (UTC), manual or auto, files, size, message
rml instance rollback fun 1
```

`rollback` without an id restores the newest snapshot, so right after an upgrade or a rollback it undoes it. It lists what would change and asks for confirmation; without a terminal pass `-y, --yes`. Before changing anything it verifies the stored files and saves the current state as an automatic snapshot. The last 10 automatic snapshots are kept; manual ones stay until `snapshot-delete`.

If a rollback, an [upgrade or repair of a modpack](instance.md#upgrade-repair) or an upgrade of [mods](resman/mods.md#upgrade), [resource packs](resman/resourcepacks.md#upgrade) and [shaders](resman/shaders.md#upgrade) is interrupted, `rml run` refuses to start the instance. `rml instance rollback <NAME>` puts it back the way it was before the interrupted change; `snapshot`, `snapshot-delete` and the `upgrade` commands of `resman` do the same before their own work.

## Storage

Snapshots live in `<instance>/.rml/snapshots`; each distinct file is stored once, so repeated snapshots are cheap. `instance delete` removes them with the instance and `instance clone` copies them. They are not a backup of the instance: keep copies elsewhere for that. Symbolic links are saved as links and never followed. Close the game before rolling back.
