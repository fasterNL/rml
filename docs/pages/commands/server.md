# server

*Available when `rml` is built with the `server` feature (enabled by default).*

```sh
rml server create my --version 1.21.1
rml server start my
rml server console my
rml server send my "say hello"
rml server stop my
```

Creates and runs your own Minecraft servers, vanilla, with a [core](#cores) for mods or plugins, or from [a jar of your own](#a-jar-of-your-own), such as Beta 1.7.3. The list of servers you play on, shown in the game, is something else: [`rml resman servers`](resman/servers.md).

A server runs in the background and goes on when `rml` and the terminal are closed. It does not start by itself with the computer.

Each server is a directory in `servers_path` (default `~/rml/servers/<NAME>`) with everything of it: the world, `server.properties`, the server files (`server.jar` and, with a core, its files), logs, and `rml-server.json` with the settings of `rml`.

## create

```sh
rml server create <NAME> --version <VERSION> [OPTIONS]
```

Downloads the server file from Mojang (or the core, see [cores](#cores)) and installs the Java the version needs, if `rml` does not have it yet. There are vanilla server files for Minecraft 1.2.5 and newer; older versions need [a jar of your own](#a-jar-of-your-own).

A server needs the [Minecraft EULA](https://aka.ms/MinecraftEULA) to be accepted. `create` asks for it; without a terminal pass `--accept-eula`.

| Option | Meaning |
| --- | --- |
| `--version` | Minecraft version. With `--jar` it is guessed if it is left out |
| `--accept-eula` | Accept the EULA without being asked |
| `--address` | Who can connect: `localhost` (default, only this computer), `0.0.0.0` (every network), or one IP address or host name of this computer |
| `--core` | What runs the server: `vanilla` (default), `fabric`, `quilt`, `neoforge`, `forge`, `paper`, `purpur` or `folia`, see [cores](#cores), or `custom` with `--jar` |
| `--jar <FILE>` | A server jar of your own, which is copied into the server, see [below](#a-jar-of-your-own) |
| `--core-version <BUILD>` | Build of the core, with a core other than vanilla. Default: the newest stable one |
| `--port` | Port, 25565 for a new server |
| `-r, --ram` | Memory: `4G` (default), `512M`, or a number of gigabytes |
| `--java` | Another Java: a runtime name, a path or a command |
| `--jvm-args` | More arguments for Java |
| `--auto-restart` | Start again after a crash, at most 3 times in 10 minutes. Off by default |
| `--backup-before-start` | Before each start back up a world that changed, and keep this many such backups. Off by default |
| `--online-mode` | `false` lets players in without a Minecraft account |
| `--white-list` | `true` lets in only players on the whitelist. `rml` turns it off for new servers, as new versions of Minecraft would let nobody in |
| `--max-players`, `--gamemode`, `--difficulty`, `--motd` | The common settings of Minecraft |
| `--seed` | Seed of the world |
| `--set KEY=VALUE` | Any other property of `server.properties`; may be repeated |
| `--icon <NAME>` | Icon of the server, see [icon](#icon) |

`rml` does not make tunnels: for players from the internet your router has to forward the port.

With `--online-mode false` and an address other than `localhost`, anyone who reaches the server can join under any name, also that of an operator. `rml` warns about it.

Servers of 1.7 to 1.18 have a known hole in their logging (Log4Shell) that players can use through the chat. `rml` closes it as [Mojang describes](https://www.minecraft.net/en-us/article/important-message--security-vulnerability-java-edition).

### from an instance

```sh
rml server create <NAME> --from-instance <INSTANCE> --world <WORLD>
```

Makes a server to play a world of an [instance](instance.md) with others: its Minecraft version and loader, a copy of the world, its enabled mods, its `config/` and a free port. The instance stays as it is. Mods for clients only are left out and listed, as are those of which it could not be found out. Then the server is installed as usual. The other options of `create` work too, except `--version`, `--core`, `--core-version`, `--jar`, `--loads` and `--seed`.

## builds

```sh
rml server builds --core <CORE> --version <VERSION> [--json]
```

Lists the builds of a core for a Minecraft version, newest first; they are what `--core-version` of `create` and `edit` takes. The one installed without it is marked. Vanilla has no builds. `--json` prints a list of `{"id", "stable", "default"}`. In `rml tui` the menu `m` of a server opens it for its core and version.

## cores

A core is what runs the server besides Mojang's, with mods or plugins:

| Core | Loads | Directory |
| --- | --- | --- |
| `fabric`, `quilt`, `neoforge`, `forge` | mods | `mods/` |
| `paper`, `purpur`, `folia` | plugins | `plugins/` |

Without `--core`, the server is `vanilla`, which has neither. See [mods and plugins](#mods-and-plugins). Quilt loads most Fabric mods. Forge is offered for Minecraft 1.6 and newer.

Folia runs plugins made for it only: most plugins do not support it. It can only be backed up while the server is stopped.

Without `--core-version` the newest stable build of the core is installed. If the core has no stable build for the Minecraft version, the newest build is installed, with a warning.

## a jar of your own

For versions before 1.2.5, of which Mojang offers no server file, and for cores that `rml` does not know, bring the server jar yourself. `rml` installs the Java for the version, starts the server and does the rest as for any other. It does not download such jars.

With a file:

```sh
rml server create old --jar ~/Downloads/server.jar --version b1.7.3
```

Or with a directory: make one in `servers_path`, put the jar into it, and with it a world or anything else that belongs to the server. `rml server list` shows it as `not set up`. Then:

```sh
rml server adopt "beta 1.7.3"
```

| Option of `adopt` | Meaning |
| --- | --- |
| `--version` | Minecraft version, as Mojang names it: `b1.7.3`, `a1.2.6`, `1.0`. By default it is guessed from the jar, its name or that of the directory: `beta 1.7.3` is `b1.7.3` |
| `--jar <FILENAME>` | Which jar in the directory, if there are several |
| `--accept-eula` | Accept the EULA without being asked. It is not asked for if `eula.txt` accepts it already |

`adopt` also takes the settings of `create`, such as `--port` and `--ram`, and [`--loads`](#what-the-jar-loads). It leaves the files in the directory as they are and changes only those lines of `server.properties` that you give an option for. If something fails, the directory stays.

- The jar has to be one that `java -jar` starts. `rml` never replaces or deletes it. To update it, stop the server and replace the file; for a jar with another name use `rml server edit <NAME> --jar <FILENAME>`.
- `rml server edit <NAME> --version` changes which version the jar counts as, and with it the Java. It does not get another jar.
- Another core is refused while the jar is named `server.jar`, as it would be replaced: rename it first.
- Its mods or plugins are managed as those of any other server, see [below](#what-the-jar-loads).
- A backup of a running server older than 1.7.2 takes some seconds more, as such versions go on writing after they say that the world is saved.

### what the jar loads

To manage [mods and plugins](#mods-and-plugins), `rml` has to know what the jar loads. It recognises the server launchers of Fabric, Quilt and Forge, Paper, Purpur, Folia, Spigot and CraftBukkit. Of another jar the directory tells, if there is only `mods/` or only `plugins/` in that of the server. `rml server status` shows it as `loads`. If it is not known, or wrong, choose it:

```sh
rml server edit <NAME> --loads <VALUE>
```

| `--loads` | Meaning |
| --- | --- |
| `auto` | Find it out, the default |
| `fabric`, `quilt`, `neoforge`, `forge` | Mods of this loader |
| `plugins` | Plugins for Bukkit and Spigot |
| `paper`, `purpur`, `folia` | Plugins for this core |
| `mods` | Mods of another loader. The files are managed, but nothing is installed or upgraded from Modrinth |

`create --jar` and `adopt` take it too. It does not change the jar or what it does.

## mods and plugins

```sh
rml modrinth install luckperms --server my
rml resman plugins list --server my
rml resman plugins upgrade --server my --all
rml resman mods disable lithium --server other
```

`modrinth install --server` takes the version for the Minecraft version and core of the server, adds the dependencies it requires, shows the plan and asks (`--yes` does not). What Modrinth marks as only for clients is refused. The [plugins](resman/plugins.md) and [mods](resman/mods.md) of a server are managed with `--server <NAME>` in place of a directory.

Installing and upgrading need a stopped server. If something fails, the files are put back as they were; the ones an upgrade replaced are kept in `rml-host/replaced/` until the next one. Files that you put into the directory by hand work too.

## install

```sh
rml server install <FILE.mrpack> [--name NAME] [--accept-eula]
```

Creates a server from a Modrinth modpack: its Minecraft version and loader, the files that are not only for clients, and its settings. The server is named after the pack without `--name`. The address, the port and `online-mode` are those of a new server, whatever the pack says, and RCON is off. If something fails, no server is left.

## start, stop, restart

```sh
rml server start <NAME> [--accept-eula]
rml server stop <NAME> [--force]
rml server restart <NAME> [--force]
```

`start` installs what is missing and returns once the server is on its way. If it does not start, the end of its output is shown. A start never updates the build of the core: it keeps the one the server has.

`stop` lets the server save its world and waits up to 60 seconds. If it is still not done, it goes on stopping, and `--force` ends it at once: what is not saved is lost.

If the background process of a server was killed but its Java still runs, the server is `orphaned`: it cannot be controlled or started a second time. `stop --force` ends exactly this Java, on Linux and macOS after asking it to save.

## status, list

```sh
rml server status [NAME] [--public-ip] [-j]
rml server list [-j]
```

`list` also shows directories with a jar that are [not set up](#a-jar-of-your-own) yet. In JSON they have `"found": true`, `jars` and `version`.

`status` shows the state, address, process, uptime, core (if not vanilla) and who is online. States are `stopped`, `starting`, `running`, `stopping`, `crashed` and `orphaned`. `list` shows the core and its build after the Minecraft version. `-j, --json` prints `name`, `path`, `config` and `status`; `config.icon` is there when an icon is set. `status.core` and `status.build` hold the core and its build. `server list --json` shows them too.

`status` also shows where others reach the server, each address with its network and adapter, such as `local network, wlan0` or `ZeroTier, zt6q3klagi` (`networks` in JSON; `lan_addresses` has the private addresses alone); nothing is sent for that, and a server on `localhost` has none. A running server also says which changed settings and properties wait for a restart (`pending_restart` in JSON, `{"error": "..."}` if that cannot be found out), by name only. `--public-ip` asks `https://api.ipify.org` for the public address, which thereby learns it (`public_address` in JSON). It is never asked without the option. The address does not tell whether others can connect: a router usually needs a forwarded port.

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

Takes the options of `create`, except the EULA and the seed, including `--core` and `--core-version` (see [another core](#another-core)). `--jar` is here the name of a jar in the directory of the server, with `--core custom` if the server is not a custom one yet. `--unset` puts back the default of a property, or of `ram`, `java`, `jvm-args`, `auto-restart`, `backup-before-start`, `backup-every`, `backup-every-keep` and `icon`. An unset `server-ip` means every network. Comments and other lines of `server.properties` stay as they are.

A running server uses the changes after `rml server restart`; the [schedule of backups](#scheduled-backups) needs none.

`--set-stdin <KEY>` sets a property to a line read from the standard input, so that a password is not an argument:

```sh
rml server edit my --set-stdin rcon.password < password.txt
```

### Another Minecraft version

```sh
rml server edit <NAME> --version <VERSION> [--allow-downgrade]
```

The server has to be stopped. Its world, if it has one, is backed up first, and the server files and Java of the new version are installed at once; if anything fails, the server stays as it was. A version that did not come out later than the present one needs `--allow-downgrade`: Minecraft cannot read a world of a newer version safely. To go back with the world, restore the backup of `update`.

The new version takes the newest stable build of the core, unless `--core-version` is given. Fabric and Quilt keep their build if it supports the new version.

### Another core

```sh
rml server edit <NAME> --core <CORE> [--core-version <BUILD>]
rml server edit <NAME> --core-version <BUILD>
rml server edit <NAME> --update-core
```

The server has to be stopped. Its world is backed up first, and the new files and Java are downloaded before anything is replaced; if anything fails, the server stays as it was. `--core` without `--core-version` takes the newest stable build. `--update-core` moves to the newest stable build of the present core, and needs a core other than vanilla and custom. It cannot be combined with `--version`, `--core`, `--core-version` or `--jar`.

`mods/` and `plugins/` are left alone. Warnings go to stderr, for example about files that the new core does not load or that were made for another, and about a Nether or End that the new core does not find where it looks.

## icon

```sh
rml server create my --version 1.21.1 --icon grass
rml server edit my --icon sword
rml server edit my --unset icon
```

`--icon <NAME>` chooses one of the icons in the `icons` directory of the configuration (see [`rml init`](../getting-started/init.md#icons)). An unknown name is an error: nothing is created or saved.

The icon is stored as `icon` in `rml-server.json`, and its picture is copied to `server-icon.png` of the server. Players see it in their server list after a restart. The copy is made only when:

- the picture is 64x64. Otherwise there is a warning and no copy;
- the icon is not `unknown`, which is never copied. Choosing `unknown` or no icon removes an earlier copy;
- the `server-icon.png` is not your own: a file that rml did not write is never overwritten or deleted.

Without a chosen icon, `unknown` is shown.

## players

```sh
rml server players <NAME> [-j]
rml server players <NAME> <ACTION> [PLAYER] [--reason TEXT]
```

Without an action it lists who is online, the whitelist, the operators and the bans. The actions are `kick`, `ban`, `pardon`, `ban-ip`, `pardon-ip`, `op`, `deop`, `whitelist-add`, `whitelist-remove`, `whitelist-on` and `whitelist-off`.

A running server is told by its own commands. Of a stopped one entries can only be removed (`pardon`, `pardon-ip`, `deop`, `whitelist-remove`): adding needs the running server. The whitelist itself is switched on a stopped server with `rml server edit --white-list`. The lists of versions before 1.7.6 are text files and are read too.

A player name has up to 16 letters, digits and `_`, and a reason is one line without `@` and `§`, so that nothing else can be typed into the console through them.

## backup, backups, restore

```sh
rml server backup <NAME> [--keep N]
rml server backups <NAME> [-j]
rml server restore <NAME> [BACKUP] [-y]
```

Backups of the world (`level-name`) are in `rml-backups/worlds/` of the server, in the same format as [those of the game](resman/worlds.md). `--keep` deletes all but the newest.

A running server can be backed up: it stops saving (`save-off`), writes the world (`save-all flush`), the world is copied and saving is turned on again (`save-on`), also when something fails. The background process does all of it, so it is finished even if the command is interrupted. If the server does not say within 60 seconds that the world is saved, no backup is made. Saving that you had turned off yourself stays off, which versions since 1.13 can tell.

On Paper, Purpur and Folia the Nether and the End are in `<world>_nether` and `<world>_the_end`; these are in the backup too. Worlds that plugins make are not: `rml` warns about them when the core changes. A running Folia cannot be backed up: stop it first.

`restore` needs a stopped server. It puts back the newest backup, or the one named, and first backs up the world it replaces.

### scheduled backups

```sh
rml server edit my --backup-every 6 --backup-every-keep 10
rml server edit my --backup-every off
```

While the server runs, its world is backed up every so many hours (1 to 720), and the newest of these backups are kept: 5 without `--backup-every-keep`. Other backups are not counted or removed. `status` shows the schedule. A running Folia is skipped.

## world import

```sh
rml server world import <NAME> <SOURCE> [--allow-newer] [-y]
```

Replaces the world of a stopped server with the one in a folder or a zip file, a backup too. The world it had is backed up first. It asks before; without a terminal pass `-y, --yes`. A world last played in a newer Minecraft than the server is refused unless `--allow-newer`; if neither tells, `rml` says that it could not check.

## rename, clone

```sh
rml server rename <NAME> <NEW_NAME>
rml server clone <NAME> <NEW_NAME>
```

Both need a stopped server. `clone` copies it without its logs and backups and gives the copy a free port, which it says. A server whose world is a link cannot be copied: both would write into the same world.

## datapack

```sh
rml server datapack list <NAME> [-j]
rml server datapack add <NAME> <PACK> [--reload]
rml server datapack remove <NAME> <PACK> [--reload]
rml server datapack enable <NAME> <PACK> [--reload]
rml server datapack disable <NAME> <PACK> [--reload]
```

Data packs came with Minecraft 1.13. `add` takes a `.zip` file, or the Modrinth slug or ID of a data pack, of which the newest version for the Minecraft version of the server is downloaded. `disable` renames the file to `.zip.disabled`; a pack that is a folder cannot be disabled. `remove` deletes the file or folder without asking. A running server notices a change after `reload`, which `--reload` sends. Packs that change world generation need a restart.

## delete

```sh
rml server delete <NAME> [-y]
```

Deletes the directory of the server with its worlds. It asks first; without a terminal pass `-y, --yes`. A running server has to be stopped before.

## In rml tui

The screen `Hosting` (`9`, or `rml tui hosting`) lists your servers with their version, state and players. It is read again about every second; while another screen is open, more rarely, and the line at the top says which servers run. Directories with [a jar of your own](#a-jar-of-your-own) that are not set up yet are at the end: `Enter` opens the form of `adopt`. The menu `m` of a server also renames it, copies it and imports a world, and the settings have the schedule of backups. On the worlds of an instance, `m` has **Play with friends**, the form of `create --from-instance` for the selected world.

| Tab | What it shows |
| --- | --- |
| Console | The output of the running server and a line for commands. Of a stopped one, the end of the last log and how it ended |
| Players | Who is online, the whitelist, operators and bans |
| Settings | Address, port, memory, version, the `Core` and `Core build` lines, the other settings, the `Icon` line, then every other line of `server.properties`. `Enter` twice edits one; empty puts the default of the first ones back. `Enter` on `Core` lists the cores, on `Core build` the builds of the core, on `Loads` of a server with a jar of your own [what the jar loads](#what-the-jar-loads). The `Icon` line: `Enter` opens the list of icons, and `default (none chosen)` removes the choice. Passwords are hidden, also while typed. Another version, core or build is asked about first. A running server uses a change after a restart; what waits for one is named below the list |
| Mods or Plugins | Those of a server that loads them, with version and state. If it is not known what a jar of your own loads, `Enter` chooses it |
| World | Backups of the world and data packs |

| Key | Action |
| --- | --- |
| `n` | New server: the form of `create`, with the core and its build, which runs in a terminal and asks for the EULA |
| `s` | Start or stop. A server that did not stop, or lost its background process, can be ended by force, after a question |
| `r` | Restart |
| `p` | Play the selected instance, version or directory and join. It asks first if that has another Minecraft version than the server |
| `d` | Delete a stopped server, after a question |
| `w` | Why a crashed server crashed |
| `i` | Ask `api.ipify.org` for the public IP; refused in offline mode. The local addresses are on the Console and Settings tabs |
| `m` | Form of `edit`, with the core and its build, back up, the log, `send`, end by force |
| `a` | Players: add to the whitelist, make an operator, ban, kick. World: add a data pack |
| `b` | World: back the world up |
| `h`/`l`, left, right | Console, players, settings, world |
| `Enter` | Type a command, or go into the players, settings or world; `Esc` leaves |
| `Enter` on a player | What can be done; a ban and operator rights are asked about |
| `Enter`, `r` on a backup | Restore it, after a question. Inside the list `r` does not restart |
| `Space`, `d` on a data pack | Enable or disable it; delete it, after a question |
| `a`, `Space`, `d`, `u` on mods or plugins | Search Modrinth for this server; enable or disable; delete, after a question; upgrade all, with the plan shown first |
| `Up`/`Down` | On the command line: earlier commands |
| `PgUp`, `PgDn`, `Home`, `End` | Scroll the console |
| `/` | Search the console: `Enter` and `Up` find older matches, `Down` newer ones |

A server started here goes on when the interface is left, its terminal is closed or `Ctrl+C` is pressed; leaving says so. If the EULA was not accepted yet, starting asks for it.

