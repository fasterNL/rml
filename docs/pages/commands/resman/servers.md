# `rml resman servers`

List, add and remove the multiplayer servers of the game. To run a server yourself use [`rml server`](../server.md).

*Available when `rml` is built with the `resman-servers` feature (enabled by default).*

```sh
rml resman servers <list|add|remove> [--instance-name NAME | --game-path DIR] [OPTIONS]
```

The list is `servers.dat`, the one the game shows. The game directory is `--game-path DIR`, or the [instance](../instance.md) `--instance-name NAME`; without either, the current directory if it has an instance `rml.json`, else `~/.minecraft`. What `rml` does not change in the file stays as it was. A damaged file is an error and is left alone.

The game writes this file itself, so change the list while it is not running. `rml` refuses to while a game it started for the instance runs; other games it cannot see.

To start the game on a server, use [`rml run --server`](../run.md); shell completion offers the addresses of the chosen instance.

## list

```sh
rml resman servers list --instance-name fun [-j]
```

Number, name and address, in the order of the file. Servers the game keeps but does not show are marked `hidden`. `-j, --json` adds the icon, a PNG in base64.

## add

```sh
rml resman servers add --instance-name fun <NAME> <ADDRESS>
```

Adds to the end of the list. `ADDRESS` is `HOST`, `HOST:PORT` or `[IPv6]:PORT`.

## remove

```sh
rml resman servers remove --instance-name fun <SERVER> [-y]
```

`SERVER` is a name, an address or a number from `list`. If more than one server fits, nothing is removed and they are listed. It asks first; without a terminal pass `-y, --yes`.

## In `rml tui`

On the Content screen the Servers tab lists them with their icons. `Enter` or `p` starts the game and joins the selected server, `n` adds one, `d` removes one after a `y`. A directory without saved launch settings opens the form of `run` with the server filled in, to choose the version.
