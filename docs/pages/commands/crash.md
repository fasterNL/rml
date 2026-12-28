# crash

```sh
rml crash [INSTANCE] [--file PATH] [--game-path DIR] [-j]
```

Reads the logs of the last run and says why the game stopped, with the line it rests on, the mods involved, a fix and, where one applies, the `rml` command for it. Nothing is changed.

| Argument | Description |
| --- | --- |
| `INSTANCE` | [Instance](instance.md) to look at. Without it: the current directory if it has `rml.json`, else `~/.minecraft`. |
| `--game-path <DIR>` | Another game directory. |
| `--file <PATH>` | Analyse only this log or crash report. |
| `-j, --json` | Print JSON. |

The last run is read from the newest of `logs/rml-latest.log` and `logs/latest.log`, with the `crash-reports/*.txt` and `hs_err_pid*.log` written during it. Older reports are listed as left out; pass one to `--file` to read it. Of a large log the first 512 KiB and the last 4 MiB are read.

Recognised: wrong Java version, out of memory, a killed process, invalid JVM options, missing or incompatible mod dependencies (Fabric, Quilt, NeoForge, Forge), duplicate mods, mixin failures, mods for another loader, missing classes or methods, OpenGL and GLFW failures, damaged jar or zip files, damaged world data, authentication problems and native JVM crashes.

Each finding has a confidence: `high` when the failing program names the cause itself, `medium` when it is inferred, `low` for a hint that may be unrelated. With nothing better than `low` the command says that the cause is unknown and shows the key exception lines. It exits with 0 in that case too, and with 1 when there is nothing to read.

Access tokens are hidden, the home directory is shown as `~` and other user names are masked. Still look through the output before you share it.

`rml crash --server <NAME>` says why one of [your own servers](server.md) crashed, from its console log, `logs/latest.log` and its crash reports; `-j` works as above. In `rml tui` it is `w` on a crashed server of the Hosting screen.
