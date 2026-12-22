# rml

Command-line launcher for Minecraft Java Edition.

## Build

Use a Rust toolchain with edition 2024 support. Check out the repositories
as siblings. This release uses rmlib 0.16 and musutils 0.8.

```sh
git clone -b dev https://github.com/musdev13/musutils
git clone -b dev https://github.com/musdev13/rmlib
git clone -b dev https://github.com/musdev13/rml
cd rml
cargo install --path . --locked
```

## First launch

Install Java for the selected Minecraft version and put it on PATH.
The doctor command checks Java and directory permissions. Add
`--network` to request the Minecraft version manifest.

```sh
rml init
rml doctor
rml config show
rml versions fetch-list --version-type release --page 1 --count 10
rml versions install 1.21.1 --soft
rml login ms login --save
rml profiles list
rml run 1.21.1 --profile YourPlayerName
```

Use `rml config path` to find paths.json. To save launch settings, run
`rml run 1.21.1 --profile YourPlayerName --instance-output`. Start the
saved instance with `rml run --instance ~/.minecraft`. Use
`--native-path DIR` for a custom native library directory.

Keep authentication JSON and `run --just-command` output private. Both can
include access tokens. Profile metadata from `profiles show` omits tokens.
Microsoft logout clears ms.json. Remove saved profiles separately with
`rml profiles delete YourPlayerName`.

## Mods and resource packs

```sh
rml modloaders fabric install 1.21.1 latest
rml modrinth search sodium --loader fabric --game-version 1.21.1 --json
rml modrinth install sodium --game-path ~/.minecraft --loader fabric --game-version 1.21.1
rml resman mods list --json
rml resman mods update --file ~/.minecraft/mods/example.jar --game-version 1.21.1 --loader fabric --check
rml resman resourcepacks toggle --file ~/.minecraft/resourcepacks/example.zip
```

Replace example filenames with existing files. Omit `--check` to install
a newer compatible release. Updates preserve the original filename and
disabled state. Update and remove keep a hard-linked backup with the suffix
`.removed`. Move the backup elsewhere before another update. Pack toggles
rename ZIPs on disk. Select enabled packs in the game settings.

## Changes in 0.16

- Pages start at 1. Use `--version-json PATH` for a local version manifest.
  The `-j` and `--json` flags select machine-readable output.
- Pass `--game-path` after the Modrinth install subcommand and `--save`
  after the Microsoft login or data subcommand.
- Command errors return a nonzero status. Diagnostics go to stderr.
- A minimal build is available with `cargo build --no-default-features`.
  Run `make check` for formatting, Clippy, feature checks and tests.
