# gui

```sh
rml gui [PAGE]
rml gui library
```

`rml` in a window. It is still being built: the Library is complete, the other pages say that they are not ready yet. For everything else use [`rml tui`](tui.md) or the commands.

The command is there when `rml` was built with the feature `gui`, which is off by default:

```sh
cargo build --release --features gui
```

Building needs no further packages. On Linux the window uses the libraries of the desktop when it opens: `libwayland-client` or `libX11`, and `libxkbcommon`.

`PAGE` is one of `home`, `library` (the default), `modrinth`, `versions`, `servers`, `accounts`, `skins`, `logs`, `commands`, `clean`, `appearance`, `settings`.

## Library

Instances as tiles or as a list, game folders and installed versions. The list of game folders is the one of `rml tui`. The menu of an instance opens with `…` or the right mouse button.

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

## What is running

Installations, deletions and other changes run one after another. The button at the top right lists them with the stage, files, bytes and speed. A download can be stopped there: what is already there stays, and starting again goes on from it. What failed stays in the list until you dismiss it.

Closing the window while something runs asks first, then ends the game and the downloads.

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
| `mode` | `dark`, `light`, `system` |
| `density` | `compact`, `cozy`, `comfortable` |
| `radius` | Roundness of corners, 0 to 16 |
| `scale` | Size of everything, 0.85 to 1.3 |
| `font` | `inter`, `manrope`, `mono`, `system` |
| `navPosition` | `left`, `top`, `icons` |
| `navOrder`, `navHidden` | Lists of pages |
| `libraryView` | `grid`, `list` |

## Without a graphics card

If there is no usable graphics card or driver, the window is drawn by the processor. `ICED_BACKEND=tiny-skia` asks for that always.
