# Initializing paths
After installation, you should **initialize rml** and optionally change the default paths in the configuration.

To do this, run the following command:
```sh
rml init
```
Then check your `~/.config` or `%AppData%` directory for rml configuration

# Icons

`rml init` also installs the standard icons into `icons` in the configuration directory (`~/.config/rml/icons`, or `%AppData%\rml\icons` on Windows). It adds the missing ones only: `unknown`, `grass`, `chest`, `sword` and `server`. `rml init --force` rewrites these five and leaves the other files there. Your own icons are PNG files in the same directory; the name of an icon is its file name without `.png`. See [instance](../commands/instance.md#icon) and [server](../commands/server.md#icon).

# Languages

`rml init` also puts the languages of the [window](../commands/gui.md#language) into `langs` in the configuration directory. As with the icons, it adds the missing ones only, and `rml init --force` rewrites `en.json`, `uk.json` and `ru.json`. The commands themselves are in English.

# paths config
**by default:**
```json
{
  "assets_path": "~/rml/assets",
  "libs_path": "~/rml/libs",
  "versions_path": "~/rml/versions",
  "auth_path": "~/rml/auth",
  "runtime_path": "~/rml/runtime",
  "instances_path": "~/rml/instances",
  "servers_path": "~/rml/servers"
}
```
- **assets_path** - where game assets will be downloaded
- **libs_path** - where game libraries will be stored
- **versions_path** - where game versions will be...
- **auth_path** - where authentication data will be stored, [encrypted](../commands/profiles.md#encryption)
- **runtime_path** - where Java for the game versions will be installed
- **instances_path** - where [instances](../commands/instance.md) are stored (optional)
- **servers_path** - where [your own servers](../commands/server.md) are stored (optional)

# config

```sh
rml config path
rml config show
rml config set <KEY> <PATH>
rml config unset <KEY>
```

`<KEY>` is one of `versions`, `assets`, `libs`, `auth`, `runtime`, `instances`, `servers`.

- `path` prints the location of `paths.json`.
- `show` prints the effective directories as JSON, environment overrides included. `--sizes` adds `sizes`: `bytes`, `files` and `unreadable` of every data directory; links inside one are not followed.
- `set` stores a directory in `paths.json`; a relative path is made absolute. Files are not moved.
- `unset` puts the default back in `paths.json`.

For one process, these variables override `paths.json`: `RML_VERSIONS_PATH`, `RML_ASSETS_PATH`, `RML_LIBS_PATH`, `RML_AUTH_PATH`, `RML_RUNTIME_PATH`, `RML_INSTANCES_PATH`, `RML_SERVERS_PATH`. `rml run --instances DIR` sets the instances directory for one launch.

# Checking the config

Before running any command, `rml` validates `paths.json` and prints a warning to stderr if it is invalid — the command still runs, so a stale config never blocks you.

To check your config without changing anything, run a command that only reads, for example:

```sh
rml java list
```

If no config warning is printed, the config is valid.

**After updating `rml`, check the config once.** New releases may add config fields (for example, `auth_path` appeared in `rmlib` 0.10); an older `paths.json` will then produce a warning. Run `rml init --force` to rewrite it with the current defaults. This discards any custom paths you set, and your changes in the standard icons, themes and languages. Without `--force`, `rml init` only adds the files that are missing, such as the languages for `rml gui`.
