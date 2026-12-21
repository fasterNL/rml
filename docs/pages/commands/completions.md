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

To enable Bash completions in future sessions, save the generated script in a directory loaded by Bash completion:

```sh
mkdir -p ~/.local/share/bash-completion/completions
rml completions bash > ~/.local/share/bash-completion/completions/rml
```

For Zsh, save it in a directory on `fpath` with a filename beginning with `_`, such as `_rml`, then restart Zsh or run `compinit`. For Fish, save it as `~/.config/fish/completions/rml.fish`.

The script is generated from the installed `rml` binary, so it includes the commands and flags enabled in that build.
