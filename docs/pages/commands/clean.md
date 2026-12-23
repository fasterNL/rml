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

Only what has the shape and place of the launcher's own files is removed:

| Category | Removed only if |
| --- | --- |
| Libraries | `group/artifact/version/artifact-version[-classifier].jar` |
| Natives | a directory of `libs/natives` that holds native libraries and nothing else |
| Assets | `objects/<2 hex>/<40 hex>`, and indexes that list objects with hashes and sizes |
| Versions | `<id>.json` and a client jar with the described SHA-1 |
| Loader profiles | a profile with `inheritsFrom`, `mainClass` and `libraries` |
| Java | a completely installed `jre-legacy`, `java-runtime-*`, `adoptium-java-N` or `openjdk-N` |
| Unfinished files | the launcher's temporary names, where it writes |

Anything else you put there stays, as do directories that were already empty.

A shared directory that another launcher may use is left alone, with the reason: one in a `.minecraft` directory, or one with `launcher_profiles.json`, `launcher_accounts.json`, `prismlauncher.cfg` or `multimc.cfg` in it or above it, also through a link. No option overrides this.

Instances, worlds, accounts, snapshots and `~/.minecraft` are never touched, and links are not followed. `clean --yes` does not run while something is being installed.

`clean` knows about the instances and versions of this configuration. If you use the shared directories in other ways, such as `rml run --versions` with another directory and the shared libraries, look at the preview first. A Java runtime that only `rml run --java` uses counts as unused.
