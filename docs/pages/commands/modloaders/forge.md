```sh
rml modloaders forge <COMMAND>
```

manage Forge modloader versions

*Available when `rml` is built with the `forge` feature (enabled by default).*

Forge is offered for Minecraft 1.6 and newer. For an older version both commands end with an error before anything is downloaded.

## fetch-list

```sh
rml modloaders forge fetch-list [OPTIONS] <VERSION_ID>
```

fetch Forge versions for a Minecraft version, newest first

### Arguments

| Argument       | Description                            |
| -------------- | -------------------------------------- |
| `<VERSION_ID>` | Minecraft version ID (e.g., `1.20.1`). |

### Options

| Option                | Description                                  | Default |
| --------------------- | -------------------------------------------- | ------- |
| `-p, --page <PAGE>`   | Specifies the page to display.               | `1`     |
| `-c, --count <COUNT>` | Specifies the number of versions to display. | `10`    |
| `-j, --json`          | Outputs the result in JSON format.           | —       |
| `-h, --help`          | Displays help information.                   | —       |

### Examples

Fetch the latest 10 Forge versions for Minecraft `1.20.1`:

```sh
rml modloaders forge fetch-list 1.20.1
```

Fetch the second page with 5 versions, in JSON format:

```sh
rml modloaders forge fetch-list 1.20.1 --page 2 --count 5 --json
```

## install

```sh
rml modloaders forge install [OPTIONS] <VERSION_ID> [FORGE_VERSION]
```

install a Forge modloader version, with Minecraft and its Java

### Arguments

| Argument          | Description                                                                               |
| ----------------- | ----------------------------------------------------------------------------------------- |
| `<VERSION_ID>`    | Minecraft version ID to install Forge for.                                                |
| `[FORGE_VERSION]` | Forge version to install, or `latest` (default): the newest one, not the recommended one. |

The Forge version is the short one, without the name of the Minecraft version: `47.4.32`, `14.23.5.2864`.

### Options

| Option                           | Description                                    | Default |
| -------------------------------- | ---------------------------------------------- | ------- |
| `-v, --versions <VERSIONS_PATH>` | **Optional.** Path to the versions directory.  | —       |
| `-l, --libs <LIBS_PATH>`         | **Optional.** Path to the libraries directory. | —       |
| `-a, --assets <ASSETS_PATH>`     | **Optional.** Path to the assets directory.    | —       |
| `-h, --help`                     | Print help.                                    | —       |

For Minecraft 1.13 and newer the installation runs a few programs of Forge, which make its client out of that of Mojang. This can take a few minutes, and their output is shown.

### Exit code

If the installation fails, an error is printed and the exit code is `1`.

This also applies when only some library or asset downloads failed. Run the same command again: it goes on with what is missing. An installation that was interrupted does not count as installed.

### Examples

Install the newest Forge for Minecraft `1.20.1`:

```sh
rml modloaders forge install 1.20.1
```

Install Forge `14.23.5.2859` for Minecraft `1.12.2`:

```sh
rml modloaders forge install 1.12.2 14.23.5.2859
```

Install Forge with all custom paths:

```sh
rml modloaders forge install 1.20.1 47.4.32 --versions ./versions --libs ./libraries --assets ./assets
```

Then start it:

```sh
rml run 1.20.1 --forge 47.4.32
```
