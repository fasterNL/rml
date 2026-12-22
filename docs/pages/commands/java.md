# `rml java`

List Java runtimes managed by `rml` and Java installations detected on the system:

```sh
rml java list
```

Each entry shows the selector name accepted by `rml run --java`, its version, source
(`rml runtime` or `system`) and executable path. Names such as `java-runtime-gamma`
refer to runtimes installed by `rml versions install --ijava`; system entries use
names such as `system-java-21`.

## Install

Install the default Mojang runtime for a Java major version:

```sh
rml java install 21
```

Supported defaults are Java 8, 16, 17, 21 and 25. To choose another Mojang component,
pass it explicitly:

```sh
rml java install 21 --component java-runtime-gamma
```

## Verify and repair

Check a runtime's install marker, executable and Java release metadata. Use `--repair`
to reinstall a damaged rml-managed runtime:

```sh
rml java verify java-runtime-gamma
rml java verify java-runtime-gamma --repair
```

If the runtime metadata is damaged or missing, pass its Java major with `--major` so
`rml` can select the appropriate installer, for example `--repair --major 21`.
System Java entries can be checked but cannot be repaired by `rml`; use the operating
system's package manager for those.

## Remove

Remove an rml-managed runtime by its selector name:

```sh
rml java remove java-runtime-gamma
```

System Java installations cannot be removed with this command.

Select a listed runtime by name:

```sh
rml run 1.21.1 --java java-runtime-gamma
rml run 1.21.1 --java system-java-21
```

`--java` also accepts an executable path or command available on `PATH`.
