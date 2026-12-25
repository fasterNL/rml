# server

*Available when `rml` is built with the `server` feature (enabled by default).*

```sh
rml server create my --version 1.21.1
rml server start my
rml server console my
rml server send my "say hello"
rml server stop my
```

Creates and runs your own vanilla Minecraft servers. The list of servers you play on, shown in the game, is something else: [`rml resman servers`](resman/servers.md).

A server runs in the background and goes on when `rml` and the terminal are closed. It does not start by itself with the computer.

Each server is a directory in `servers_path` (default `~/rml/servers/<NAME>`) with everything of it: the world, `server.properties`, `server.jar`, logs, and `rml-server.json` with the settings of `rml`.

## create

```sh
rml server create <NAME> --version <VERSION> [OPTIONS]
```

Downloads the server file from Mojang and installs the Java the version needs, if `rml` does not have it yet. There are server files for Minecraft 1.2.5 and newer.

A server needs the [Minecraft EULA](https://aka.ms/MinecraftEULA) to be accepted. `create` asks for it; without a terminal pass `--accept-eula`.

| Option | Meaning |
| --- | --- |
| `--version` | Minecraft version |
| `--accept-eula` | Accept the EULA without being asked |
| `--address` | Who can connect: `localhost` (default, only this computer), `0.0.0.0` (every network), or one IP address or host name of this computer |
| `--port` | Port, 25565 for a new server |
| `-r, --ram` | Memory: `4G` (default), `512M`, or a number of gigabytes |
| `--java` | Another Java: a runtime name, a path or a command |
| `--jvm-args` | More arguments for Java |
| `--auto-restart` | Start again after a crash, at most 3 times in 10 minutes. Off by default |
| `--online-mode` | `false` lets players in without a Minecraft account |
| `--white-list`, `--max-players`, `--gamemode`, `--difficulty`, `--motd` | The common settings of Minecraft |
| `--seed` | Seed of the world |
| `--set KEY=VALUE` | Any other property of `server.properties`; may be repeated |

`rml` does not make tunnels: for players from the internet your router has to forward the port.

With `--online-mode false` and an address other than `localhost`, anyone who reaches the server can join under any name, also that of an operator. `rml` warns about it.

Servers of 1.7 to 1.18 have a known hole in their logging (Log4Shell) that players can use through the chat. `rml` closes it as [Mojang describes](https://www.minecraft.net/en-us/article/important-message--security-vulnerability-java-edition).

## start, stop, restart

```sh
rml server start <NAME> [--accept-eula]
rml server stop <NAME> [--force]
rml server restart <NAME> [--force]
```

`start` installs what is missing and returns once the server is on its way. If it does not start, the end of its output is shown.

`stop` lets the server save its world and waits up to 60 seconds. If it is still not done, it goes on stopping, and `--force` ends it at once: what is not saved is lost.

If the background process of a server was killed but its Java still runs, the server is `orphaned`: it cannot be controlled or started a second time. `stop --force` ends exactly this Java, on Linux and macOS after asking it to save.

## status, list

```sh
rml server status [NAME] [-j]
rml server list [-j]
```

`status` shows the state, address, process, uptime and who is online. States are `stopped`, `starting`, `running`, `stopping`, `crashed` and `orphaned`. `-j, --json` prints `name`, `path`, `config` and `status`.

## console, send

```sh
rml server console <NAME> [--lines NUMBER]
rml server send <NAME> <COMMAND>
```

`console` shows the last lines (50), follows the output and sends what you type. `Ctrl+C` and the end of the input only leave the console: the server goes on. `stop` typed there stops the server.

`send` runs one command and prints what the server answers within two seconds.

The output of the last start is also in `logs/rml-console.log` of the server, and that of the one before in `rml-console.1.log`.

## edit

```sh
rml server edit <NAME> [OPTIONS] [--set KEY=VALUE] [--unset KEY]
```

Takes the options of `create`, except the version, the EULA and the seed. `--unset` puts back the default of a property, or of `ram`, `java`, `jvm-args` and `auto-restart`. An unset `server-ip` means every network. Comments and other lines of `server.properties` stay as they are.

A running server uses the changes after `rml server restart`.

## delete

```sh
rml server delete <NAME> [-y]
```

Deletes the directory of the server with its worlds. It asks first; without a terminal pass `-y, --yes`. A running server has to be stopped before.

## In rml tui

The screen `Hosting` (`9`, or `rml tui hosting`) lists your servers with their version, state and players. It is read again about every second; while another screen is open, more rarely, and the line at the top says which servers run.

| Tab | What it shows |
| --- | --- |
| Console | The output of the running server and a line for commands. Of a stopped one, the end of the last log and how it ended |
| Players | Who is online |
| Settings | Address, port, memory and the other settings, then every other line of `server.properties`. `Enter` twice edits one; empty puts the default of the first ones back. A running server uses a change after a restart |

| Key | Action |
| --- | --- |
| `n` | New server: the form of `create`, which runs in a terminal and asks for the EULA |
| `s` | Start or stop. A server that did not stop, or lost its background process, can be ended by force, after a question |
| `r` | Restart |
| `p` | Play the selected instance, version or directory and join. It asks first if that has another Minecraft version than the server |
| `d` | Delete a stopped server, after a question |
| `m` | Form of `edit`, the log, `send`, end by force |
| `h`/`l`, left, right | Console, players, settings |
| `Enter` | Type a command, or go into the settings; `Esc` leaves |
| `Up`/`Down` | On the command line: earlier commands |
| `PgUp`, `PgDn`, `Home`, `End` | Scroll the console |
| `/` | Search the console: `Enter` and `Up` find older matches, `Down` newer ones |

A server started here goes on when the interface is left, its terminal is closed or `Ctrl+C` is pressed; leaving says so. If the EULA was not accepted yet, starting asks for it.

