# clean

```sh
rml clean [--dry-run] [--yes] [--versions] [-j]
```

Frees space in the shared directories of `paths.json`: asset objects and indexes, libraries, natives, loader profiles whose game version is gone, unfinished downloads older than an hour, and Java runtimes installed by `rml` that no installed version or instance uses.

| Option | Description |
| --- | --- |
| (none), `--dry-run` | Only list what would be removed, with sizes. |
| `-y, --yes` | Remove it. |
| `--versions` | Also remove the versions and loader profiles that no instance uses. `rml run` may use them, so they stay unless asked for. |
| `-j, --json` | `dry_run`, `total_bytes`, `items`, `refused`, `failed`. |

What cannot be proven unused is kept. If an instance, a version description or an asset index cannot be read, the categories that depend on it are left alone and the reason is printed. The same happens when no installed version is found. Versions that cannot be downloaded again (Forge, OptiFine and other custom ones) are never removed.

Instances, worlds, accounts, snapshots and `~/.minecraft` are never touched, and links are not followed. `clean --yes` does not run while something is being installed.

`clean` knows about the instances and versions of this configuration. If you use the shared directories in other ways, such as `rml run --versions` with another directory and the shared libraries, look at the preview first. A Java runtime that only `rml run --java` uses counts as unused.
