# discord

```sh
rml discord enable [STATE]
rml discord disable [STATE]
rml discord show [-j]
rml discord preview [STATE]
rml discord edit <STATE> [OPTIONS] [--unset <FIELD,...>]
rml discord set <KEY> <VALUE>
rml discord unset <KEY>
```

Shows in your Discord profile what you play:

```text
          Playing rml
[cover]   Fabulously Optimized, 26.2
(player)  World "Valley"
          12:34 elapsed
[ Get RML ]
[ Get modpack ]
```

It is off until `rml discord enable`. Everybody who sees your profile sees the card, with the address of the server you play on: `rml discord set hide-address true` hides it.

Discord has to run on the same computer, with sharing of your activity turned on in its settings. It can be opened after the game. A missing, closed or hanging Discord never delays or stops a game and prints nothing; `rml discord show` says why nothing is to be seen.

## States

| State | When | First line | Second line |
| --- | --- | --- | --- |
| `launcher` | [`rml tui`](tui.md) or [`rml gui`](gui.md) is open and no game runs | `In the launcher` | `Not playing yet :3` |
| `install` | Something is downloaded for a game | `Installing {instance}` | `{stage}: {percent}` |
| `singleplayer` | You play in your own world | `{instance}, {version}` | `World "{world}"` |
| `multiplayer` | You play on a server | `{instance}, {version}` | `{server} ({players} of {max})` |

While the game loads and in its menu, `singleplayer` has `Loading` or `In the menu` for its second line. Every state has `Away` there, except `install`, when mouse and keyboard were not touched for ten minutes. A second line that you took away stays away.

The time is one clock for everything: it begins when `rml tui` or `rml gui` is opened, or with the command that starts the game, and goes on from the launcher to a world, to a server and back.

`enable` and `disable` without a state switch the whole activity. States that are off one by one are remembered; a second `enable` turns all of them on. `enable` with a state also turns the activity on, and only for that state if it was off.

### A state that is off

The next one that is on is shown instead:

```text
multiplayer → singleplayer → launcher → nothing
install → launcher → nothing
```

The whole card is that of the other state, with its lines, pictures and buttons. On a server `{world}` is then the name of the server, as `{server_name}`, but there is no icon of the server and no `join` button.

## Lines

`--line1` and `--line2` take up to 128 characters, and `none` takes the line away. Values in braces are filled in:

| Value | What | States |
| --- | --- | --- |
| `{instance}` | Instance, or `Minecraft` without one | all but `launcher` |
| `{version}`, `{loader}` | Minecraft version, mod loader | all but `launcher` |
| `{account}` | Nickname | all |
| `{mods}` | How many mods are on | all but `launcher` |
| `{stage}`, `{percent}` | What is being installed, and how much of it is done | `install` |
| `{world}` | Name of the world | `singleplayer` |
| `{server}` | Address of the server; with the port only for `localhost`, `127.0.0.1` and `::1` | `multiplayer` |
| `{server_name}` | Its name in the server list of the game, or `Minecraft Server` | `multiplayer` |
| `{players}`, `{max}` | How many play on the server, and how many can | `multiplayer` |
| `{action}` | `Loading`, `In the menu`, `Playing`, `Tabbed out` or `Away` | `singleplayer`, `multiplayer` |

A value of another state is refused. One that is not known, such as `{loader}` without a loader, takes the comma beside it and the brackets or quotes around it along: `{server} ({players} of {max})` becomes `play.example.org` if the server does not answer.

`Tabbed out` means that another window is in front.

## Pictures

`--large` and `--small` take:

| Picture | What | Without it |
| --- | --- | --- |
| `minecraft` | A grass block, or dirt in a snapshot | |
| `launcher` | The sign of rml | |
| `server` | Icon of the server | `launcher`; no small picture |
| `player` | Your head | `launcher`; no small picture |
| `cover` | Icon of the modpack on Modrinth | `minecraft`; no small picture |
| `loader` | The mod loader | `minecraft`; `launcher` in `launcher` |
| `https://…` | Your own picture, by a link of up to 256 characters | |
| `none` | No picture | |

Discord takes no files from your disk. Icons of servers come from `api.mcsrvstat.us` and heads from `mc-heads.net`: the address or the nickname is in the link. Skins of Ely.by are not known there.

## Buttons

`--button1` and `--button2` take a text of up to 32 characters and what the button opens, or only the latter for the usual text. Others press them; Discord does not show you your own.

| Button | Opens | Usual text | Shown |
| --- | --- | --- | --- |
| `modpack` | Page of the modpack | `Get modpack` | if the instance is a modpack from Modrinth |
| `join` | The site of rml, with the address and the version in the link. The site does not show them yet | `Join Server` | on a server that others can reach, unless the address is hidden |
| `rml` | Page of rml | `Get RML` | always |
| `profile` | Your profile on Ely.by | `Ely.by profile` | with a login to the site ([`rml ely session`](ely.md)), unless the nickname is hidden |
| `https://…` | Your link, which can have values: they are encoded | `Open link` | if all its values are known |
| `none` | No button | | |

As long as you do not change them, the buttons are:

| State | Buttons |
| --- | --- |
| `launcher` | `rml` |
| `install`, `singleplayer` | `rml` and `modpack` |
| `multiplayer` | `modpack`, or `rml` without a modpack, and `join` |

`join` and the icon of the server leave out `localhost`, `192.168.…` and other addresses of a home network: they are of no use to others.

## edit

| Option | Description |
| --- | --- |
| `--line1 <TEXT>`, `--line2 <TEXT>` | The lines, or `none`. |
| `--large <PICTURE>`, `--small <PICTURE>` | The pictures, or `none`. |
| `--time <BOOL>` | Whether to show the time. |
| `--button1 [<TEXT>] <BUTTON>`, `--button2 [<TEXT>] <BUTTON>` | The buttons, or `none`. |
| `--unset <FIELD,...>` | Put the default back: `line1`, `line2`, `large`, `small`, `time`, `button1`, `button2` or `all`. |

Give the state first: `rml discord edit launcher --button1 none`.

## set

| Key | Default | Description |
| --- | --- | --- |
| `hide-address` | `false` | `hidden server` instead of the address. No icon of the server and no `join` button; a server name with an address in it becomes `Minecraft Server`. |
| `hide-world` | `false` | `Hidden world` instead of the name of the world. |
| `hide-nick` | `false` | `player` instead of your nickname. No head and no `profile` button. |
| `idle` | `10` | Minutes until `Away`, up to 1440; `0` for never. |

What is hidden is neither in the lines nor in the links and texts of pictures and buttons.

## Examples

```sh
rml discord enable
rml discord edit singleplayer --line2 "{action} in {world}" --large launcher
rml discord edit multiplayer --button1 "Our site" https://example.org
rml discord edit launcher --line2 none --button1 none
rml discord set hide-address true
rml discord preview multiplayer
rml discord disable launcher
```

`preview` draws the card of a state with example values, also of one that is off. Discord gets nothing.

`show` prints the settings; with `-j` as JSON: `enabled`, `states`, `hide_address`, `hide_world`, `hide_nick`, `idle`, `obstacles` (why nothing is shown) and `problems` (what of the file cannot be used; a broken `hide-` key hides). A state has `on`, `shown_as` (the state shown for it, or `null`), its fields, and `changed` with the names of those that are not the default.

The settings are in `discord.json` in the configuration directory of `rml`, beside `paths.json`. A running game takes over changes within seconds; one started while the activity was off stays without it. `discord.lock` beside it tells `rml tui` and `rml gui` that a game has the card.

## In rml tui

**Discord activity** in Settings (`7`) opens a screen with the states, their fields and the card, which changes as you type. `Tab` goes to the next state, the arrows choose a field and go through pictures and buttons, `Ctrl+R` puts a default back, `Enter` saves everything and `Esc` drops it.

## In rml gui

**Discord activity** in Settings switches it at once, and **Set up** opens the same fields with a card, [as a page of the window](gui.md#discord-activity).

## What is known

| Minecraft | |
| --- | --- |
| 1.20.2 and newer | Everything |
| 1.5 to 1.20.1 | The log does not say when you leave a server: `multiplayer` stays until you open a world or leave the game |
| older | Only that the game runs |

- Old versions do not tell which world is open, so the second line of `singleplayer` is `Playing`.
- Players are asked for once a minute, as the server list of the game does. A server that is only found by an SRV record in DNS may not answer.
- `Tabbed out` is known only on Windows. So is `Away` in a game; on Linux it is shown in `rml tui`, counted from the last key, and in `rml gui`, where the mouse counts too. A gamepad does not count as activity.
- With `--offline` nothing is asked for in the network: no `cover`, `modpack`, `profile` and players.

## The Discord application

The name in the profile and the pictures `minecraft`, `launcher` and `loader` belong to an application on the [Discord developer portal](https://discord.com/developers/applications). A build of `rml` has the number of one inside, and `RML_DISCORD_APP_ID` takes the place of it, to try another. Its **Rich Presence** page needs pictures under these names:

| Name | Picture |
| --- | --- |
| `launcher` | The sign of rml |
| `minecraft`, `minecraft-snapshot` | The game, and its snapshots |
| `fabric`, `quilt`, `neoforge` | The mod loaders |

`RML_DISCORD_PIPE` is the pipe or socket of a Discord that is not found by itself.
