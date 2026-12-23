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

The game output is also saved to `<instance>/logs/rml-latest.log`, with the access token masked.

When the game exits with a failure, `play` suggests [`rml crash`](crash.md). The exit code is the game's.

An instance can [back up its worlds](world.md#before-every-launch) before every launch.

If the instance names an account profile that does not exist, `play` stops; it does not switch to offline play.

With Ely.by the `authlib-injector` patch must be installed (`rml login ely --patch`).
