# Quick start

An **instance** is a separate game directory with its own version, mod loader and settings. Two commands are enough:

```sh
rml instance create fun --version 1.21.1 --fabric -u Alex
rml play fun
```

`play` installs the game, the loader and Java when they are missing, then starts the game. Later launches need no network.

From a Modrinth modpack:

```sh
rml instance install pack.mrpack --name fun
rml play fun
```

With a Microsoft account, sign in once and name the saved profile:

```sh
rml login ms login --save
rml instance edit fun --profile <NAME>
```

See [instance](../commands/instance.md) and [play](../commands/play.md).
