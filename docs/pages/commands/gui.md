# gui

```sh
rml gui [PAGE]
rml gui library
```

`rml` in a window: instances, modpacks, Modrinth and CurseForge, versions, servers, accounts, skins and logs. Commands that ask questions open in a terminal window: that of the variable `TERMINAL`, or one that is installed.

A double click on the file of `rml` in the file manager opens the window too. In a terminal, `rml` without arguments still prints the help.

On Linux the file has to be [executable](../getting-started/installation.md#releases), and the file manager has to run programs. Some do not, such as Files of GNOME: use `rml gui` there.

The command is in the release files `rml-gui` and `rml-all`, and in a build with the feature `gui`, which is off by default:

```sh
cargo build --release --features gui
```

Building needs no further packages. On Linux the window uses the libraries of the desktop when it opens: `libwayland-client` or `libX11`, and `libxkbcommon`.

`PAGE` is one of `home`, `library` (the default), `modrinth`, `versions`, `servers`, `accounts`, `skins`, `logs`, `commands`, `clean`, `appearance`, `settings`.

## Library

Instances as tiles or as a list, game folders and installed versions. The list of game folders is the one of `rml tui`. The menu of an instance opens with `…` or the right mouse button.

A new instance can have Fabric, Quilt, NeoForge or Forge. Those that have no release for the chosen Minecraft version are named below the choice.

Play installs and checks what is missing, starts the game and shows its log. The game goes on when you leave that page. **Play offline** checks nothing.

| Key | What it does |
| --- | --- |
| `/` | Go to the filter |
| `n` | New instance |
| `a` | Add a game folder |
| `r` | Read everything again |
| `1` to `9` | Open that entry of the navigation |
| `Alt`+`Left` | Back |
| `Esc` | Close the dialog or menu |

## Instances

The page of an instance has its mods, packs, shaders, worlds, servers, screenshots, snapshots, log and settings. **Check for updates** shows a plan first; nothing changes before you accept it. With [an API key](curseforge.md#the-api-key) it asks CurseForge too, and the plan says where each file is from.

An instance made of a modpack from Modrinth or CurseForge has **Update modpack** and **Repair modpack** in the menu `…`. Both show what would be added, replaced and removed. Files of your own that would be replaced are marked. Worlds are backed up and a snapshot is taken first.

To import an instance, a `.mrpack` or a `.zip` from CurseForge, open **Import** or drop the file on the window.

Where files are managed, **Open folder** shows them in the file manager and **Copy path** copies where they are. This is also so for servers.

## Modrinth

**Find on Modrinth** on the page of an instance or a server opens the search for it, with the type of content, the Minecraft version and the loader chosen. What is installed there already is marked. The page of a project shows how far an installation is.

**Install by name or hash** takes several names at once, such as `sodium lithium`, and installs them with their dependencies. An instance gets a snapshot first.

## CurseForge

The switch on the page of Modrinth searches [CurseForge](curseforge.md) instead, with the same type, version, loader and instance. Without [an API key](curseforge.md#the-api-key) the page says how to get one, and the rest of the window works. Your own servers take only from Modrinth.

Some files are [for a browser only](curseforge.md#files-for-a-browser). The plan lists them: **Open page** leads to the download, **Search the downloads** plans again with what is in the downloads folder.

An instance whose modpack still lacks such files is marked as **Unfinished** in the library. **Finish** on its page opens the repair of the modpack with what is in the downloads folder. The instance can be played before that; the window warns about it.

## Servers

**Your own jar** on the page of a new server runs [a server jar that you bring](server.md#a-jar-of-your-own), for example of Beta 1.7.3. A directory with a jar that you put into the servers directory yourself is listed under **Not set up**: **Set up** makes it a server and leaves its files as they are. Its mods or plugins have the same tab as those of other servers; if the window cannot tell [what the jar loads](server.md#what-the-jar-loads), it asks there.

A server goes on when the window is closed. **Let friends join** lists the addresses for this computer, the home network and the internet, each with its network: the local one, or a VPN such as ZeroTier. Your public address is asked for only when you press the button.

## Discord activity

**Settings** has a switch that shows [what you play](discord.md) in your Discord profile, and says there why nothing is to be seen. **Set up** opens a page with the states, the fields of the one you choose, and its card, which changes as you type. While the activity is on, a state has a switch of its own; **General** hides the address, the world or the nickname in all of them.

**Insert a value** beside a line lists what this state can fill in. A value of another state is marked, and nothing is saved until it is corrected. The page is written by **Save changes**; the switch in Settings works at once. A game that runs takes changes over too, unless it was started with the activity off.

The card of the launcher is shown while the window is open and makes way for a game.

## What is running

A server of yours that runs is shown at the top of every page, also if it was started elsewhere: a click opens its console. If several run, it opens the list of servers.

Installations, deletions and other changes run one after another. The button at the top right lists them with the stage, files, bytes and speed. A download can be stopped there: what is already there stays, and starting again goes on from it. Only the installer of NeoForge or Forge runs to its end. What failed stays in the list until you dismiss it.

Closing the window while something runs asks first, then ends the game and the downloads.

## Language

English, Ukrainian and Russian. The window takes the language of the system; another one is chosen on **Appearance**, under *Text and shape*, and shows at once. Commands, their output and messages of the system stay in English.

`rml init` puts the languages into `langs/` of the configuration directory, one JSON file each. The window offers those it finds there when it starts, so you can change a text or add a language: copy `en.json` to a name such as `de.json`, write what the language calls itself into `language` → `name`, and translate. Words in curly braces are filled in and stay as they are. Texts that are missing come from the program. Without any file the languages of the program are used.

`rml init` adds only files that are missing. After an update, `rml init --force` renews those of the program, over your changes in them; other files stay.

## Skins and accounts

The window renews saved accounts that are about to expire, at start and every hour, and says so if one needs a new sign-in. After **Ely.by in the browser** it also connects the same account on the ely.by site, opening the browser once more if needed.

An account of the ely.by site, which keeps your skins, is not the same as an ely.by game account. Add one or more of them on **Accounts**, by the key or from the browser as in [`rml ely session`](ely.md#session), and link each to its game account: a **Skins** button then shows there. Microsoft accounts and offline names cannot be linked.

On **Skins**, drag the large player to turn it and use the wheel to come closer.

## Themes and preferences

The window uses the [themes](tui.md#screens) in `themes/` of the configuration directory, each in a light and a dark form. Colours that could not be read are corrected. A theme may have an object `gui`, which only the window reads:

```json
{
  "name": "Mine",
  "roles": { "accent": "#89b4fa" },
  "gui": {
    "background": "#11111b",
    "light": { "background": "#eff1f5", "primary": "#1e66f5" }
  }
}
```

`gui` takes `background`, `surface`, `raised`, `overlay`, `sunken`, `text`, `muted`, `quiet`, `line` and `primary`. What is directly in it is for the form the theme is made for, which `"mode": "light"` or `"dark"` can name; `light` and `dark` are for one form each.

Preferences are in `gui.json` in the configuration directory. Keys that `rml` does not know are kept. A file that is not valid JSON is reported and left as it is.

| Key | Values |
| --- | --- |
| `theme` | Name of a theme |
| `language` | `system` or the name of a file in `langs/`, such as `uk` |
| `mode` | `dark`, `light`, `system` |
| `density` | `compact`, `cozy`, `comfortable` |
| `radius` | Roundness of corners, 0 to 16 |
| `scale` | Size of everything, 0.85 to 1.3 |
| `font` | `inter`, `manrope`, `mono`, `system` |
| `navPosition` | `left`, `top`, `icons` |
| `navOrder`, `navHidden` | Lists of pages |
| `libraryView` | `grid`, `list` |
| `checkUpdates` | `true` to look for a newer release when the window opens; off by default |

## Files dropped on the window

On the page of an instance, a mod, resource pack, shader pack or world is added to it. On the page of a server, its mods or plugins and data packs are added, and a world replaces the world of the server after a question; the old one is backed up. A file that is there already is only replaced after a question.

From any page, a modpack or an instance of Prism or MultiMC goes to the import page, and a server jar to a new server.

## Servers, worlds and updates

- The menu of a server renames it, copies it and imports a world. The server has to be stopped.
- Its settings can back the world up every so many hours while it runs.
- On the worlds of an instance, "Play with friends" makes a server of a world, and "Import a world" adds one.
- The settings check for a newer release and add `rml` to the application menu (Linux and BSD).

## Without a graphics card

If there is no usable graphics card or driver, the window is drawn by the processor. `ICED_BACKEND=tiny-skia` asks for that always.
