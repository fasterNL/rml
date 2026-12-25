# clean

```sh
rml clean [--dry-run] [--yes] [--versions] [-j]
```

Frees space in the shared directories of `paths.json`: asset objects and indexes, libraries, natives, loader profiles whose game version is gone, unfinished downloads older than an hour, and Java runtimes installed by `rml` that no installed version, instance or [server](server.md) uses.

| Option | Description |
| --- | --- |
| (none), `--dry-run` | Only list what would be removed, with sizes. |
| `-y, --yes` | Remove it. |
| `--versions` | Also remove the versions and loader profiles that no instance uses. `rml run` may use them, so they stay unless asked for. |
| `-j, --json` | `dry_run`, `total_bytes`, `items`, `refused`, `failed`. |

What cannot be proven unused is kept. If an instance, a version description or an asset index cannot be read, the categories that depend on it are left alone and the reason is printed; a server that cannot be read keeps only Java. The same happens when no installed version is found. Versions that cannot be downloaded again (Forge, OptiFine and other custom ones) are never removed.

Only what has the shape and place of the launcher's own files is removed:

| Category | Removed only if |
| --- | --- |
| Libraries | `group/artifact/version/artifact-version[-classifier].jar` |
| Natives | a directory of `libs/natives` named like a Mojang version that holds native libraries and nothing else |
| Assets | objects named by the SHA-1 of their content; indexes named like Mojang's that list objects with hashes and sizes |
| Versions | a Mojang version id: `<id>.json` and a client jar with the described SHA-1 |
| Loader profiles | a profile with the `id` its loader gives it, `inheritsFrom`, `mainClass` and `libraries` |
| Java | a completely installed `jre-legacy` or `java-runtime-*` with its `.manifest.json`, `adoptium-java-N` or `openjdk-N`, with everything in it |
| Unfinished files | the launcher's temporary names, where it writes |

Anything else you put there stays, as do directories that were already empty. A Mojang version id is a release (`1.21.1`, `26.1`), a pre-release, release candidate or snapshot, or an old alpha or beta; versions with other names are yours.

Nothing records which jars `rml` downloaded for versions that are gone, so a jar of your own in the exact library layout inside `libs` counts as unused. Keep your files outside the shared directories.

A shared directory that another launcher may use is left alone, with the reason: one in a `.minecraft` directory, or one with `launcher_profiles.json`, `launcher_accounts.json`, `prismlauncher.cfg` or `multimc.cfg` in it or above it, also through a link. No option overrides this.

Instances, servers, worlds, accounts, snapshots and `~/.minecraft` are never touched, and links are not followed. `clean --yes` does not run while something is being installed.

`clean` knows about the instances and versions of this configuration. If you use the shared directories in other ways, such as `rml run --versions` with another directory and the shared libraries, look at the preview first. A Java runtime that only `rml run --java` uses counts as unused.

Only versions in the configured `versions_path` are known. If you point it to another directory, the libraries and assets of versions left in the old one look unused and can be removed. They are downloaded again when the version is installed.
