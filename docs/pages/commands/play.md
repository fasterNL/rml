# play

```sh
rml play <NAME> [OPTIONS]
```

Installs what the [instance](instance.md) is missing (version, mod loader, Java), then starts it with its settings.

| Option | Description |
| --- | --- |
| `--server <HOST[:PORT]>` | Join a server on start. |
| `--world <NAME>` | Open a world (its folder in `saves`); Minecraft 1.20 or newer. Conflicts with `--server`. |
| `--width <W>`, `--height <H>` | Window size; give both. |
| `--just-command` | Install what is missing and print the launch command without starting. Like `run --just-command`, it includes the access token: do not share it. Stdout carries only the command; progress goes to stderr. |
| `--log-file <PATH>` | Write the game output to this file instead of the terminal. |
| `--offline` | Do not refresh the token and do not install anything. |
| `--wrapper <COMMAND>`, `--env <KEY=VALUE>` | [Wrapper and environment](#wrapper-and-environment). |

The game output is also saved to `<instance>/logs/rml-latest.log`, with the access token masked.

## Signals

On `SIGINT` (`Ctrl+C`), `SIGHUP` (the terminal is closed) and `SIGTERM`, `play` asks the game to end, waits for it, records the time played and exits with 128 plus the signal (130, 129, 143). The same signal again kills the game at once. After `SIGHUP` or `SIGTERM` a game still running 30 seconds later is killed; after one `Ctrl+C` it is waited for, so it can finish saving. A signal ignored when `play` starts, as under `nohup`, stays ignored.

When the game exits with a failure, `play` suggests [`rml crash`](crash.md). The exit code is the game's.

An instance can [back up its worlds](world.md#before-every-launch) before every launch.

If the instance names an account profile that does not exist, `play` stops; it does not switch to offline play.

With Ely.by the `authlib-injector` patch must be installed (`rml login ely --patch`).

## Wrapper and environment

```sh
rml play fun --wrapper "gamemoderun mangohud" --env MANGOHUD_CONFIG=fps_only=1
```

`--wrapper` puts a command before Java; quotes work as in `--jvm-args`. It replaces the wrapper [stored with the instance](instance.md#create), and `--wrapper ""` starts Java directly. `--env` may be repeated and wins over a stored variable of the same name. `rml run` has both options too, and reads the stored ones with `--instance` and `--instance-file`.

The command must be on `PATH` or an absolute path, else nothing starts. With `--just-command` the printed line includes the variables and the wrapper, quoted for a POSIX shell. The exit code is that of the wrapper, which normally passes on the code of the game.

## Playtime

Each launch of an instance is [counted](shortcuts.md#playtime).
