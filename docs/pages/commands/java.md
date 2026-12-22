# `rml java`

List Java runtimes managed by `rml` and Java installations detected on the system:

```sh
rml java list
```

Each entry shows the selector name accepted by `rml run --java`, its version, source
(`rml runtime` or `system`) and executable path. Names such as `java-runtime-gamma`
refer to runtimes installed by `rml versions install --ijava`; system entries use
names such as `system-java-21`.

Select a listed runtime by name:

```sh
rml run 1.21.1 --java java-runtime-gamma
rml run 1.21.1 --java system-java-21
```

`--java` also accepts an executable path or command available on `PATH`.
