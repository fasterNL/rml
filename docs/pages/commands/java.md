# `rml java`

List Java runtimes managed by `rml` and Java installations detected on the system:

```sh
rml java list
rml java list --json
rml java list -j
```

Each entry shows the selector name accepted by `rml run --java`, its version, source
(`rml runtime` or `system`) and executable path. Names such as `java-runtime-gamma`
refer to runtimes installed by `rml versions install --ijava`; system entries use
names such as `system-java-21`.

## Install

Install the default Mojang runtime for a Java major version:

```sh
rml java install 21
rml java install 21 -j
rml java install b1.7.3
rml java install b1.7.3 --fetch
rml java install b1.7.3 --version-json ./b1.7.3.json
```

When the argument is a game version ID, `rml` reads its local metadata from
`<versions>/<id>/<id>.json` and installs the Java component and major declared there.
Use `--fetch` to retrieve that version metadata from Mojang instead, or
`--version-json <PATH>` to select a local JSON file directly. The game version must
already be installed for the default local lookup.

Supported Mojang defaults are Java 8, 16, 17, 21 and 25. Java 27 installs from the
OpenJDK/Adoptium provider by default; use a runtime selector like `openjdk-27` with
`rml run --java`. To choose another Mojang component,
pass it explicitly:

```sh
rml java install 17 --component java-runtime-beta
```

Use `--provider adoptium` or `--provider openjdk` to install Eclipse Temurin, an
OpenJDK distribution, from the Adoptium API. These providers use separate selectors
such as `adoptium-java-21` and `openjdk-21`; `--component` can override the selector.
Adoptium downloads support Windows, Linux and macOS on x64 and ARM64.

```sh
rml java install 21 --provider adoptium
rml java install 21 --provider openjdk
rml java install 27
```

## Verify and repair

Check a runtime's install marker, executable and Java release metadata, and the files of
a Mojang runtime. Use `--repair` to repair a damaged rml-managed runtime:

```sh
rml java verify java-runtime-gamma
rml java verify java-runtime-gamma --repair
rml java verify java-runtime-gamma --repair --json
rml java verify adoptium-java-21 --repair
```

Repair infers the provider from `adoptium-java-*` or `openjdk-*` selectors. For a
custom component name, pass `--provider adoptium` or `--provider openjdk` explicitly.

If the runtime metadata is damaged or missing, pass its Java major with `--major` so
`rml` can select the appropriate installer, for example `--repair --major 21`.
System Java entries can be checked but cannot be repaired by `rml`; use the operating
system's package manager for those.

## Remove

Remove an rml-managed runtime by its selector name:

```sh
rml java remove java-runtime-delta
rml java remove --version 21.0.5
rml java remove java-runtime-delta --version 21.0.5 -j
```

`--version` matches the exact installed runtime version and may be used without a
runtime name when only one managed runtime has that version. If multiple runtimes
match, `rml` asks you to specify the selector. When both selector and version are
given, they must match. System Java installations cannot be removed with this command.

Every subcommand accepts `-j` or `--json`. JSON data is written to stdout; progress
and diagnostic messages go to stderr.

Select a listed runtime by name:

```sh
rml run 1.21.1 --java java-runtime-delta
rml run 1.21.1 --java system-java-21
```

`--java` also accepts an executable path or command available on `PATH`.

## Doctor

```sh
rml doctor [--network] [--json]
```

Checks that the versions, assets, libraries and accounts directories take new files, and that there is a Java: `java` on `PATH` or a runtime in the runtime directory. `--network` also fetches the Minecraft manifest. The exit status is `1` if a check fails.

`--json` prints `{"ok": bool, "checks": [...]}`. Each check has `check` (`directory`, `java` or `manifest`) and `ok`; a directory also `name` and `path`, Java `on_path` (what `java -version` said, or `null`) and `runtimes`, the manifest `error`.
