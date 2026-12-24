```sh
rml modloaders quilt <COMMAND>
```

manage Quilt modloader versions

*Available when `rml` is built with the `quilt` feature (enabled by default).*

## fetch-list

```sh
rml modloaders quilt fetch-list [OPTIONS] <VERSION_ID>
```

fetch Quilt loader versions for a Minecraft version, newest first; those with a `-` (`0.30.0-beta.2`) are betas

### Arguments

| Argument       | Description                                      |
| -------------- | ------------------------------------------------ |
| `<VERSION_ID>` | Minecraft version ID (e.g., `26.2`).          |

### Options

| Option                | Description                                      | Default |
| --------------------- | ------------------------------------------------ | ------- |
| `-p, --page <PAGE>`   | Specifies the page to display.                  | `0`     |
| `-c, --count <COUNT>` | Specifies the number of versions to display.     | `10`    |
| `-j, --json`          | Outputs the result in JSON format.               | —       |
| `-h, --help`          | Displays help information.                       | —       |

### Examples

Fetch the latest 10 Quilt loader versions for Minecraft `26.2`:

```sh
rml modloaders quilt fetch-list 26.2
```

Fetch the latest 20 Quilt loader versions:

```sh
rml modloaders quilt fetch-list 26.2 --count 20
```

Fetch the second page of Quilt loader versions:

```sh
rml modloaders quilt fetch-list 26.2 --page 1
```

Output the versions in JSON format:

```sh
rml modloaders quilt fetch-list 26.2 --json
```

Fetch a specific page with a custom number of versions:

```sh
rml modloaders quilt fetch-list 26.2 --page 2 --count 5
```

## install

```sh
rml modloaders quilt install [OPTIONS] <VERSION_ID> <QUILT_VERSION>
```

install a Quilt loader version

### Arguments

| Argument          | Description                                      |
| ----------------- | ------------------------------------------------ |
| `<VERSION_ID>`    | Minecraft version ID to install Quilt for.      |
| `<QUILT_VERSION>` | Quilt loader version to install.                |

### Options

| Option                    | Description                                                        | Default |
| ------------------------- | ------------------------------------------------------------------ | ------- |
| `-v, --versions <VERSIONS_PATH>` | **Optional.** Path to the versions directory.              | —       |
| `-l, --libs <LIBS_PATH>`  | **Optional.** Path to the libraries directory.                      | —       |
| `-a, --assets <ASSETS_PATH>` | **Optional.** Path to the assets directory.                     | —       |
| `-h, --help`              | Print help.                                                        | —       |

### Exit code

If the installation fails, an error is printed and the exit code is `1`.

This also applies when only some library or asset downloads failed. Run the same command again to download only the missing files.

### Examples

Install Quilt loader `0.29.2` for Minecraft `26.2`:

```sh
rml modloaders quilt install 26.2 0.29.2
```

Install Quilt with a custom versions directory:

```sh
rml modloaders quilt install 26.2 0.29.2 --versions ./versions
```

Install Quilt with custom libraries and assets directories:

```sh
rml modloaders quilt install 26.2 0.29.2 --libs ./libraries --assets ./assets
```

Install Quilt with all custom paths:

```sh
rml modloaders quilt install 26.2 0.29.2 --versions ./versions --libs ./libraries --assets ./assets
```
