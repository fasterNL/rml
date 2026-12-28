```sh
rml ely [OPTIONS] <COMMAND>
```

browse the skin catalogue of [ely.by](https://ely.by) and manage the skins of your account.

*Available when `rml` is built with the `ely` feature (enabled by default).*

The site has no public API for this, so these commands can stop working when it changes.

### Options

These work with every command below.

| Option | Description |
| --- | --- |
| `-j, --json` | Prints results as JSON. |
| `--cookie <KEY>` | Account key for this command only. |
| `--site-account <NAME>` | Use this saved account of the site instead of the current one. |
| `--auth-path <DIR>` | Directory holding the saved session. Defaults to `auth_path` from config. |

### Session

Reading the public catalogue needs no account. Everything else needs the site's session, which is separate from `rml login ely`: that command signs you in to the game, not to the site.

Import it from a browser where you are signed in to ely.by:

```sh
rml ely session import
rml ely session import --browser chrome
rml ely session import --browser firefox --profile ~/.mozilla/firefox/abc.default
```

`--browser` is `auto` (default), `firefox`, `floorp`, `chrome` or `chromium`. Only the ely.by cookie is read.

Current Chrome versions on Windows lock their cookies to the browser, so import does not work there. Enter the key by hand instead. Chrome import has not been tried on a real Chrome profile yet, and browser import has not been run on Windows.

#### Entering the key yourself

The key is the value of the `identity` cookie of `https://ely.by`. In the browser, open the developer tools (F12), then **Application** (Chrome) or **Storage** (Firefox), then **Cookies**. A script in the console of the browser is unlikely to help: the site hides its login cookies from scripts.

There is a shorter way in [`rml gui`](gui.md#skins-and-accounts): on the **Network** tab copy a request to ely.by with **Copy as cURL** and paste all of it as the key. `rml` finds the key in it.

```sh
rml ely session set --stdin     # asks for the key without showing it, then saves it
ELY_COOKIE=... rml ely whoami   # uses the key without saving it
rml ely --cookie KEY whoami     # the same, as an argument
rml ely session set KEY         # saves a key given as an argument
```

`--cookie` and `--site-account` win over `ELY_COOKIE`, which wins over the current saved session. Both `KEY` and `identity=KEY` are accepted.

The key gives full access to your account on the site. Arguments are visible in the shell history and the process list, so prefer `--stdin` or a variable set outside the command line.

The session is checked, then saved to `<auth-path>/ely-site.json`, [encrypted](profiles.md#encryption). It is also kept under its user name in `ely-sites.json` beside it, so that saving another account does not lose this one, with its number for the `profile` button of [`rml discord`](discord.md#buttons). The commands use the account saved last, or the one chosen in [`rml gui`](gui.md#skins-and-accounts), which also links each to a game account. `rml ely session logout` forgets the current account and leaves the others; the key itself stays valid on the site. `rml ely whoami` shows the account and the skin it wears.

Saving a session and `logout` also work when the saved files are damaged or come from another computer. If `ely-sites.json` is such a file, saving a session renames it to `ely-sites.unreadable.json` and starts a new list. While the [password store](profiles.md#encryption) with their key is closed, saving a session fails and changes nothing.

### Browsing

```sh
rml ely skins list --type slim --kind fantasy --tag anime --sort time
rml ely skins mine
rml ely skins stored
rml ely skins info 5288143
rml ely skins download 5288143 -o skin.png
rml ely skins tags anim
rml ely skins users note
```

`mine` lists the skins you uploaded, `stored` the ones you saved on the site. They take the same filters as `list`, except `--uploader`:

| Option | Description |
| --- | --- |
| `-p, --page <PAGE>` | Page number, 40 skins per page, at most 250 pages. |
| `-s, --sort <SORT>` | `best` (site default) or `time` (newest first). |
| `-t, --type <TYPE>` | `old` (64x32), `new` (64x64 classic) or `slim`. |
| `-k, --kind <KIND>` | Category, e.g. `Fantasy`. |
| `--color <HEX>` | Main color, e.g. `935614`. |
| `--tag <TAG>` | Can be repeated; matches any of the tags. |
| `--uploader <NICK>` | Only skins uploaded by this user. |
| `--sensitive` | Includes sensitive content. |

The site has no search by skin name.

`download` does not overwrite files unless `--force` is given. `--format convert` gives the legacy 64x32 layout; slim skins may stay 64x64.

### Changing skins

These commands only show what would happen. Add `--yes` to do it.

```sh
rml ely skins upload skin.png --yes
rml ely skins edit 123 --name "My skin" --tags "anime,blue" --kind fantasy --model slim --yes
rml ely skins apply 123 --yes
rml ely skins takeoff --yes
rml ely skins delete 123 --yes
```

- `upload` takes a PNG of up to 196608 bytes. If the same image already belongs to someone else, the site returns their skin: you can wear it but not edit it.
- `edit` keeps every field you do not pass. `--description` takes up to 500 characters. `--tags` replaces all tags, `--tags ""` removes them.
- `apply` works with any skin from the catalogue and prints the previous skin, so you can go back to it.
- `delete` cannot be undone and refuses a skin you are wearing.
