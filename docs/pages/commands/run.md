```sh
rml run [OPTIONS] [VERSION|INSTANCE]
```

Run Minecraft client, or start an [instance](instance.md).

### Arguments

| Argument       | Description                               |
| -------------- | ----------------------------------------- |
| `[VERSION\|INSTANCE]` | Installed version ID (e.g., `1.20.4`) or instance name. A version wins over an instance of the same name, with a warning. Optional when loading an instance file. |

### Options

| Option | Description | Default |
| --- | --- | --- |
| `-r, --ram <RAM>` | Amount of RAM allocated for JVM (e.g., `4G` or `3500M`). | `4G` |
| `-u, --username <USERNAME>` | Player nickname. With `--profile`, also selects which profile to load. | `MusPlayer` |
| `--uuid <UUID>` | Player UUID. | `00000000-0000-0000-0000-000000000000` |
| `--token <TOKEN>` | Authentication access token. | `null` |
| `--xuid <XUID>` | Xbox User ID. | `noxuid` |
| `-e, --ely` | Enable Ely.by skin system / authentication. With `--profile`, selects the `ely` profile directory. | — |
| `--no-ely` | Disable Ely.by for this launch (conflicts with `-e`). | — |
| `-p, --profile [<NAME>]` | Load account data from a saved profile. An optional name selects that profile; otherwise `--username` or `MusPlayer` is used. | — |
| `--no-profile` | Disable loading a profile for this launch (conflicts with `-p`). | — |
| `--auth-path <DIR>` | Directory holding saved profiles. | Config (`auth_path`) |
| `--instance <DIR>` | Load launch settings from `<DIR>/rml.json`; `DIR` also becomes `game_path` when unset. | — |
| `--instance-file <PATH>` | Load launch settings from an explicit JSON file. | — |
| `--jar <PATH>` | Client JAR to start instead of the installed one, see [files given directly](#jar-and-version-json-as-files). Not with NeoForge, nor with Forge for 1.13 and newer. | — |
| `--version-json <PATH>`, `--json` | Version JSON to use instead of the installed one. | — |
| `--instance-name <NAME>` | Start this [instance](#starting-an-instance), installing what it is missing. | — |
| `--instances <DIR>` | Directory holding the instances, for this process. | `instances_path` (config) |
| `--offline` | Instances only: neither refresh tokens nor install anything. | — |
| `--wrapper <COMMAND>`, `--env <KEY=VALUE>` | [Wrapper and environment](#wrapper-and-environment). | — |
| `--instance-output [<PATH>]` | Save the launch settings to a JSON file and exit. Without a value → `<game_path>/rml.json`. | — |
| `-b, --betafix` | Apply Betacraft/ely.by fix for pre-1.6 versions. | — |
| `--no-betafix` | Disable the Betacraft fix for this launch (conflicts with `-b`). | — |
| `--server <HOST[:PORT]>` | Join a server on start (conflicts with `--world`). [Saved servers](resman/servers.md) are offered by completion. | — |
| `--world <NAME>` | Open a world from `saves` on start; Minecraft 1.20 or newer. Conflicts with `--server`. | — |
| `--width <W>`, `--height <H>` | Window size; both are required together. | — |
| `--just-command` | Print the launch command instead of starting the game. An instance first gets what it is missing; the printed line includes the access token: do not share it. Stdout carries only the command. | — |
| `--log-file <PATH>` | Capture game stdout and stderr in this file while the game runs. | — |
| `--jvm-args <JVM_ARGS>` | **Optional.** Additional JVM arguments. | — |
| `--game-args <GAME_ARGS>` | **Optional.** Additional game arguments. | — |
| `--versions <VERSIONS_PATH>` | **Optional.** Path to the versions directory where JSON and client JAR are stored. | Config |
| `--assets <ASSETS_PATH>` | **Optional.** Path to the assets directory. | Config |
| `--libs <LIBS_PATH>` | **Optional.** Path to the libraries directory. | Config |
| `-g, --game-path <GAME_PATH>` | **Optional.** Path to the game directory (working directory for launch). Created if it does not exist. | `~/.minecraft` |
| `-s, --spawn-path <SPAWN_PATH>` | **Optional.** Path to the directory from which the game is launched. | `GAME_PATH` |
| `--java <RUNTIME_OR_PATH>` | **Optional.** Runtime name from `rml java list`, executable path, or command on `PATH`. | Installed Java, else a fitting Java on the system, else `java` from `PATH` |
| `--fabric <FABRIC_VERSION>` | **Optional.** Specify Fabric Loader version to run. Conflicts with `--quilt`, `--neoforge` and `--forge`. | — |
| `--quilt <QUILT_VERSION>` | **Optional.** Specify Quilt Loader version to run. Conflicts with `--fabric`, `--neoforge` and `--forge`. | — |
| `--neoforge <NEOFORGE_VERSION>` | **Optional.** Specify NeoForge version to run. Conflicts with `--fabric`, `--quilt` and `--forge`. | — |
| `--forge <FORGE_VERSION>` | **Optional.** Specify Forge version to run. Conflicts with `--fabric`, `--quilt` and `--neoforge`. | — |

Your Discord profile can show the game, see [discord](discord.md).

### Launch summary

Before starting Java, `rml run` prints the resolved launch configuration to stderr:
version ID, version metadata and client JAR paths, profile, authentication source,
nickname, UUID and XUID, Ely.by and Betacraft flags, memory, Java executable and
runtime directory, launch directories, loaders, and custom JVM and game arguments
(joined with spaces). Access tokens are shortened to six leading and six trailing
characters (for example, `eyJ0eX...Ky15mg`); short tokens are masked. With
`--log-file`, its path is printed too.

`--just-command` prints only the launch command, without this summary.

### Profiles

With `--profile` / `-p`, `rml` loads account data from a saved profile before launching:

1. The profile is looked up by the optional name after `--profile`; otherwise by `--username` (default `MusPlayer`).
2. The kind is `ely` when `-e/--ely` is set, `ms` otherwise.
3. The file is read from `<auth-path>/profiles/<kind>/<username>.json` (`--auth-path` overrides the configured `auth_path`).

**Precedence:** `--username`, `--uuid`, `--token`, `--xuid` given on the command line always override the profile values; anything not given falls back to the profile, then to the built-in defaults.

So the minimal launch from a saved profile is just the version, nickname, and `-p`:

```sh
rml run -r 6G -u Musek -e -p -g ./ --fabric 0.20.1 26.3
```

If the profile cannot be found or read, a warning is printed and the launch continues with CLI values / defaults. A profile that cannot be decrypted, because it was [encrypted](profiles.md#encryption) by another user or computer, stops the launch; the error names the command to sign in again. So does a password store that stays locked.

A profile that is not encrypted is used as usual, with a warning.

A Microsoft profile is refreshed before the launch: if its token expires within an hour, `rml` renews it with the refresh token stored in the profile and saves the profile. If that fails, a warning is printed and the saved token is used. A profile without a refresh token (saved by an older `rml`) cannot be refreshed — save it again with `rml login ms data --save`. Ely.by profiles are used as is.

Profiles are created at login time with `rml login ely --save` / `rml login ms --save`.

### Default account and offline names

A launch that gives no `--username`, `--uuid`, `--token` or `--xuid`, and whose settings name no account, uses the default account; `--no-profile` and the Ely.by switches still keep a default of the other kind out. Without one nothing changes.

| Command | Description |
|---|---|
| `rml profiles default` | Show the default account |
| `rml profiles set-default <NAME>` | A saved profile of `--provider` (`ms` or `ely`) |
| `rml profiles set-default --offline <NAME>` | An offline name, which is stored too |
| `rml profiles clear-default` | Have no default |
| `rml profiles add-offline <NAME>`, `remove-offline <NAME>` | Store or forget an offline name |
| `rml profiles list --offline` | The stored offline names |

`--auth-path` and `-j` apply to them. All commands for saved accounts are in [profiles](profiles.md).

### Settings files

A **settings file** (`rml.json`) holds launch settings — version, RAM, loader, paths, flags. It contains **no** account secrets: no UUID, token or XUID; at most `username` and the `profile` flag.

**Save the current settings:**

```sh
rml run 26.3 -r 6G -u Musek -e --fabric 0.20.1 -g ./game --instance-output
```

This writes `./game/rml.json` and exits without launching. To save anywhere:

```sh
rml run 26.3 -r 6G -u Musek -e --fabric 0.20.1 --instance-output /path/to/some.json
```

Only settings that were explicitly given are written (sparse file). Defaults and `None` fields are omitted.

**Launch from an instance:**

```sh
rml run --instance ./game
rml run --instance-file ./game/rml.json
rml run --instance-file /path/to/some.json
```

`--instance <DIR>` reads `<DIR>/rml.json` and, if `game_path` is not in the file or CLI, uses `DIR` as the game directory. Relative paths in the file start at `DIR`, as they start at its directory for an [instance](#starting-an-instance); those given as flags start at the current directory.

**Override on launch:** command-line flags win over the instance file, in memory only:

```sh
rml run --instance ./game -u Nonamepromaks -p
```

This uses the launch settings from `./game/rml.json`, but the account is `Nonamepromaks` with its profile (`-p`); the file is not modified.

**Precedence:**

1. command-line flags,
2. the instance file,
3. the profile (for the account),
4. built-in defaults.

Boolean flags can be turned off for a launch with `--no-ely`, `--no-profile`, `--no-betafix` — even if the instance file sets them.

### Paths

By default, `rml` uses the configured paths for versions, assets, and libraries.

The game directory defaults to `~/.minecraft`.

If `--spawn-path` is not specified, it defaults to the same path as `--game-path`.

### Java executable

By default, `rml` launches the game with the Java that [`rml versions install`](versions.md#installation-components) installed for this version into `runtime_path`. If it is not installed, a Java of the same version already on the system is used (from `JAVA_HOME`, `PATH` or the usual install folders), else `java` from `PATH`.

Run `rml java list` to see rml-managed and system Java runtimes, their selector names,
versions and executable paths. Use `--java <RUNTIME_OR_PATH>` to select one of those
names, or pass an executable path such as `/usr/lib/jvm/temurin-21/bin/java`.
Runtime names are suggested by shell completion. Paths are used as-is without shell
expansion.

This option also applies to `--just-command`: the printed command starts with the
resolved executable path.

### Modloaders

The `--fabric`, `--quilt`, `--neoforge` and `--forge` options allow you to run a specific modloader version.

These options are mutually exclusive. One of them also takes the place of the loader of `--instance` or `--instance-file`.

### Custom Arguments

`--jvm-args` allows you to provide additional arguments for the JVM.

`--game-args` allows you to provide additional arguments for Minecraft.

Each takes one string, which `rml` splits into arguments. The same rules apply to
`jvm_args` and `game_args` in `rml.json`:

- Whitespace separates arguments.
- Single quotes keep their content exactly as written.
- Double quotes keep spaces and single quotes; `\"` is a literal double quote.
- Outside quotes, `\'` and `\"` are a literal quote.
- Any other backslash stays as it is, also before a space, so `C:\foo`, `C:\dir\` and
  `\\server\share` need no escaping. To keep a space inside an argument, use quotes.
- `""` is an empty argument. Variables, globs and `~` are not expanded by `rml`.

An unclosed quote is an error and the game is not started.

A backslash directly before a quote escapes it, so `"C:\dir\"` is unclosed: write
`'C:\dir\'` or `"C:\dir\\"`. An apostrophe in a word must be escaped (`O\'Brien`)
or double-quoted (`"O'Brien"`).

```sh
rml run 26.2 --jvm-args '-Dorg.lwjgl.glfw.libname="/opt/my libs/libglfw.so"'
rml run 26.2 --game-args '--title "My World"'
```

Your shell processes its own quotes first; the outer single quotes above are for the
shell. In `rml.json`, JSON escaping also applies (`"C:\\foo"` means `C:\foo`).

On Windows, use double quotes outside and single quotes inside: PowerShell 5.1 loses inner
double quotes.

```sh
rml run 26.2 --jvm-args "'-Dpath=C:\My Folder' -Xss2M"
```

### Exit code

`rml run` exits with the exit code of the game. For an instance, the game's exit code is kept (see [Signals](#signals)); if the game exits with a failure, `rml run` prints the status and suggests [`rml crash`](crash.md).

If no version or instance is given, a quote in the custom arguments is not closed, the game directory cannot be created, the launch command cannot be built, an instance cannot be installed or Java cannot be started, an error is printed and the exit code is `1`. The same applies to `--just-command` and to a failed `--instance-output`.

### Examples

Start an instance, installing what it is missing:

```sh
rml run fun
```

Start an instance with a different RAM and wrapper for one launch, offline:

```sh
rml run --instance-name fun --offline -r 8G --wrapper gamemoderun
```

Run Minecraft version `26.2`:

```sh
rml run 26.2
```

Run Minecraft with `8G` of RAM:

```sh
rml run 26.2 --ram 8G
```

Run Minecraft with a custom username:

```sh
rml run 26.2 --username Mus
```

Run Minecraft with Ely.by authentication:

```sh
rml run 26.2 --ely
```

Run a Fabric installation:

```sh
rml run 26.2 --fabric 0.17.2
```

Run a Quilt installation:

```sh
rml run 26.2 --quilt 0.29.2
```

Run a NeoForge installation:

```sh
rml run 26.2 --neoforge 21.8.31
```

Run a Forge installation:

```sh
rml run 1.20.1 --forge 47.4.32
```

Apply the Betacraft fix for a pre-1.6 version:

```sh
rml run b1.7.3 --betafix
```

Use custom JVM arguments:

```sh
rml run 26.2 --jvm-args "-XX:+UseG1GC -XX:MaxGCPauseMillis=50"
```

Use custom Minecraft arguments:

```sh
rml run 26.2 --game-args "--fullscreen"
```

Open a world with a space in its name (Minecraft 1.20 and newer):

```sh
rml run 26.2 --game-args "--quickPlaySingleplayer 'New World'"
```

Use a custom game directory:

```sh
rml run 26.2 --game-path ./game
```

Use a custom launch directory:

```sh
rml run 26.2 --spawn-path ./instance
```

Use custom versions, libraries, and assets directories:

```sh
rml run 26.2 --versions ./versions --libs ./libraries --assets ./assets
```

Use a specific Java executable:

```sh
rml run 26.2 --java /usr/lib/jvm/temurin-21/bin/java
```

Print the generated launch command without starting Minecraft:

```sh
rml run 26.2 --just-command
```

Run Fabric with custom RAM and JVM arguments:

```sh
rml run 26.2 --fabric 0.17.2 --ram 8G --jvm-args "-XX:+UseG1GC"
```

Run Minecraft with custom game and launch directories:

```sh
rml run 26.2 --game-path ./game --spawn-path ./instance
```

Launch from a saved Ely.by profile (`--uuid` / `--token` would override the profile values):

```sh
rml run 26.3 -r 6G -u Musek -e -p --fabric 0.20.1
```

Launch from a profile stored in a custom directory:

```sh
rml run 26.3 -r 6G -u Musek -p --auth-path ./my-auth
```

Save the current settings as an instance and exit:

```sh
rml run 26.3 -r 6G -u Musek -e --fabric 0.20.1 -g ./game --instance-output
```

Launch from that instance:

```sh
rml run --instance ./game
```

Launch from an instance with a different account:

```sh
rml run --instance ./game -u Nonamepromaks -p
```

My full launch command _(with wayland fix for linux)_:
```sh
rml run --jvm-args "-Dorg.lwjgl.glfw.libname=/usr/lib/libglfw.so" -u Musek -e -p -r 6G 1.21.10 --fabric 0.19.3 -g ./minicraftjennymodfurryfemboys
```
> **UPD**: minecraft 26.3 works great without this fix, but I'll leave it here just in case

## Starting an instance

```sh
rml run fun
rml run --instance-name fun
rml run fun --offline
```

`rml run <NAME>` (or `--instance-name NAME`) starts an [instance](instance.md) with its settings. What it is missing (version, mod loader, Java) is installed first. `--instances <DIR>` looks in another directory for this process; the default is `instances_path` from the [config](../getting-started/init.md#config).

If an installed version and an instance have the same name, the version starts and a warning is printed; use `--instance-name` for the instance.

Every launch flag (`--ram`, `--username`, `--profile`, `--jvm-args`, `--wrapper`, `--env`, `--width`, ...) applies to that one launch and does not change the instance's `rml.json`. `--game-path` and `--instance-output` do not work with an instance: the instance is played in its own directory, and `rml instance edit` changes its settings.

`--offline` does not refresh tokens and does not install anything; a warning says when files are incomplete.

With Ely.by the `authlib-injector` patch must be installed (`rml login ely --patch`).

If the instance names an account profile that does not exist, `rml run` stops; it does not switch to offline play.

The game output is written to `<instance>/logs/rml-latest.log`, with the access token masked, unless `--log-file` is given.

An instance can [back up its worlds](resman/worlds.md#before-every-launch) before every launch. If a backup fails, the game is not started.

Each launch of an instance is [counted](shortcuts.md#playtime).

## Signals

For an instance, on `SIGINT` (`Ctrl+C`), `SIGHUP` (the terminal is closed) and `SIGTERM`, `rml run` asks the game to end, waits for it, records the time played and exits with 128 plus the signal (130, 129, 143). The same signal again kills the game at once. After `SIGHUP` or `SIGTERM` a game still running 30 seconds later is killed; after one `Ctrl+C` it is waited for, so it can finish saving. A signal ignored when `rml run` starts, as under `nohup`, stays ignored.

## JAR and version JSON as files

```sh
rml run --jar my.jar --version-json my.json
rml run 1.21.1 --jar patched.jar
rml run --version-json custom.json --fabric 0.16.0
rml run fun --jar patched.jar      # instance, for this launch only
```

`--version-json` replaces `versions/<id>/<id>.json`. The version id is the positional one, else the `id` in the JSON, else its file name; it picks the natives (`libs/natives/<id>`) and the loader profile. `inheritsFrom` is looked up in the versions directory.

The client JAR is `--jar`; else, with `--version-json`, the file of the same name ending in `.jar` beside it; else the installed one. `--jar` alone uses the JSON of the version or instance, and without either the `.json` of the same name beside the JAR. NeoForge does not take the game from the JAR, so `--jar` is refused with it and a JAR beside the JSON is not used. The same goes for Forge since Minecraft 1.13.

Paths may start with `~` or be relative to the current directory. Nothing is installed or copied for these files; if libraries of the JSON are missing, a warning says so and `rml versions install --version-json <PATH>` installs them. [`rml clean`](clean.md) does not know of libraries used only by such a JSON.

For an instance its own version is installed as usual, then the given files are used for this launch; the Java follows the given JSON. They are not saved, neither by the instance nor by `--instance-output`.

## Log4Shell

Log4j in Minecraft 1.7 to 1.18.1 has a hole that other players can use through the chat (Log4Shell). `rml` closes it at every launch, as for [servers](server.md). 1.7 to 1.16.5 need a small file of Mojang for it, `log_configs/log4j2_*.xml` in the assets directory: [`rml versions install`](versions.md#install) downloads it, or the first launch or `--just-command` if the version was installed before. Without the file, for example with `--offline`, the game does not start.

In 1.7 to 1.11.2 a chat message with `${...}` is then missing from the log; the chat itself shows it.

## Wrapper and environment

```sh
rml run fun --wrapper "gamemoderun mangohud" --env MANGOHUD_CONFIG=fps_only=1
```

`--wrapper` puts a command before Java; quotes work as in `--jvm-args`. It replaces the wrapper [stored with the instance](instance.md#create), and `--wrapper ""` starts Java directly. `--env` may be repeated and wins over a stored variable of the same name. With `--instance` or `--instance-file` the stored `wrapper`, `env` and `window` are used; `--instance-output` does not save them.

The command must be on `PATH` or an absolute path, else nothing starts. With `--just-command` the printed line includes the variables and the wrapper, quoted for a POSIX shell. The exit code is that of the wrapper, which normally passes on the code of the game.
