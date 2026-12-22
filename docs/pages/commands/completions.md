# Shell completions

For dynamic completions, including installed Minecraft version IDs, configure the shell
integration below. The older `rml completions <shell>` command only generates static
command and flag completions; it cannot suggest argument values.

## Fish

Replace any existing `~/.config/fish/completions/rml.fish` generated with
`rml completions fish` with this dynamic integration:

```fish
mkdir -p ~/.config/fish/completions
printf '%s\n' 'COMPLETE=fish rml | source' > ~/.config/fish/completions/rml.fish
```

Restart Fish or reload the file with `source ~/.config/fish/completions/rml.fish`.
This registration is exclusive, so Fish offers values returned by `rml` instead of
falling back to filesystem paths.

## Bash

Add this to `~/.bashrc`:

```bash
source <(COMPLETE=bash rml)
```

## Zsh

Add this to `~/.zshrc`:

```zsh
source <(COMPLETE=zsh rml)
```

The `COMPLETE=...` integration runs the installed `rml` binary when the shell
requests completions. It suggests installed Minecraft version IDs for `run`, `verify`,
mod loader commands, and Minecraft version filters. The list comes from the versions
directory configured in `rml config`. If that directory is missing or unreadable,
version suggestions are empty and other completions continue to work.

The `rml completions <shell>` command remains available for generating static command
and flag completion scripts when dynamic argument values are not needed.
