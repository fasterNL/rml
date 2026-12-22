# `rml verify`

Check an installed Minecraft version's client JAR, libraries and assets against the hashes in its local version and asset manifests.

```sh
rml verify <VERSION_ID> [OPTIONS]
```

| Option | Meaning |
|---|---|
| `--repair` | Redownload missing or corrupt files in the affected install stages, then verify again. |
| `--versions <DIR>` | Override the configured versions directory. |
| `--libs <DIR>` | Override the configured libraries directory. |
| `--assets <DIR>` | Override the configured assets directory. |
| `-j`, `--json` | Print a machine-readable report. |

The command exits with status `1` if files remain missing or corrupt after checking or repair. Repair needs network access to the official version and asset download URLs.

With `--repair`, `rml` prints the versions, libraries and assets directories it checks,
then reports each repair stage and download progress to stderr. The final report shows
whether all checked files were restored or lists paths that remain missing or corrupt.
Progress stays on stderr when combined with `--json`, so stdout remains valid JSON.
If the entire version directory or its JSON manifest is missing, repair resolves the
version ID from Minecraft's version manifest and reinstalls its metadata, client JAR,
libraries and assets before checking the result. This requires a version ID known to
the official manifest.

```sh
rml verify 1.21.1 --json
rml verify 1.21.1 --repair
```
