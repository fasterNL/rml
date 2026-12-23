# world

```sh
rml world <list|backup|restore|backups> <INSTANCE>
```

Worlds of an [instance](instance.md): the folders in `saves`.

## list, backups

```sh
rml world list <INSTANCE> [-j]
rml world backups <INSTANCE> [WORLD] [-j]
```

`list` shows the worlds that have a `level.dat`, their size and number of backups. `backups` shows the id, size and reason of each backup, newest first. Ids are the date and time in UTC.

## backup

```sh
rml world backup <INSTANCE> [WORLD] [--keep N] [--force]
```

Backs up `WORLD`, or every world. Backups are zip files in `<instance>/rml-backups/worlds/<WORLD>/`: outside `saves`, so the game does not see them. They are deleted together with the instance and copied by `instance clone`. To keep a copy safe from a failing disk, copy it elsewhere.

An archive is read back and checked before it gets its name. `session.lock` is left out, and so are links inside the world, with a warning.

`--keep N` then deletes all but the `N` newest backups of that world. Only backups made by rml for this world are deleted; other files in the folder stay.

A world open in a running game is refused, as is one that changes during the backup; `--force` backs it up anyway and the copy may be inconsistent. Minecraft versions that do not lock `session.lock` cannot be detected: close the game first.

## restore

```sh
rml world restore <INSTANCE> <WORLD> [BACKUP] [--as NAME] [-y] [--force]
```

Restores a backup, by default the newest one not made by a restore. `--as NAME` writes it as another world.

Replacing an existing world needs `-y, --yes` or an answer at the terminal. The world is backed up first (reason `restore`), so a restore can be undone by restoring that id. The archive is checked and unpacked next to the world before anything is touched, then swapped in; if something fails, the old world stays. A world folder that is a link is not replaced.

## Interrupted operations

A killed backup or restore can leave a partial archive in `rml-backups`, or a hidden `saves/.rml-restore-*` or `saves/.rml-old-*` folder. The next `world` command or `play` cleans them up, unless an operation is still running. If the process died in the middle of the swap, the old world is moved back to its name and this is reported. A replaced world that no backup holds is never deleted: its path is printed.

## Linked `saves`

`saves` may be a symbolic link, for example to keep worlds on another disk. Backups read and restores write through it. Backups stay in the instance.

## Before every launch

```sh
rml instance edit <INSTANCE> --backup-worlds [KEEP]
rml instance edit <INSTANCE> --unset backup-worlds
```

`instance create` takes `--backup-worlds` too. [`play`](play.md) then backs up every world that changed since its newest backup, and keeps the `KEEP` (default 5) newest of these automatic backups; manual ones are not deleted. If a backup fails, the game is not started. `--just-command` makes no backups. The setting is `world_backup_keep` in `rml.json`.
