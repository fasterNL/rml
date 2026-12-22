# Shell completions

Generate completions for commands, subcommands, and flags with:

```sh
rml completions bash
rml completions zsh
rml completions fish
```

For a quick Bash session, load the script into the current shell:

```sh
source <(rml completions bash)
```

The generated scripts complete command names and flags. To enable dynamic value
completion too, use the shell integration below. It suggests installed Minecraft
version IDs for `run`, `verify`, mod loader commands, and Minecraft version filters.
The list is read from the versions directory configured in `rml config`.

For Bash, add this to `~/.bashrc`:

```sh
source <(COMPLETE=bash rml)
```

For Zsh, add this to `~/.zshrc`:

```zsh
source <(COMPLETE=zsh rml)
```

For Fish, add this to `~/.config/fish/completions/rml.fish`:

```fish
COMPLETE=fish rml | source
```

The `COMPLETE=...` integration runs the installed `rml` binary when the shell
requests completions. If the configured versions directory is missing or unreadable,
version suggestions are empty and other completions continue to work.

To enable Bash completions in future sessions, save the generated script in a directory loaded by Bash completion:

```sh
mkdir -p ~/.local/share/bash-completion/completions
rml completions bash > ~/.local/share/bash-completion/completions/rml
```

For Zsh, save it in a directory on `fpath` with a filename beginning with `_`, such as `_rml`, then restart Zsh or run `compinit`. For Fish, save it as `~/.config/fish/completions/rml.fish`.

The script is generated from the installed `rml` binary, so it includes the commands and flags enabled in that build.
