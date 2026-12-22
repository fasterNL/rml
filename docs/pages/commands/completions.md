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
mod loader commands and Minecraft version filters, plus Java runtime names for
`run --java`. Minecraft versions come from the configured versions directory; Java
runtime names come from `runtime_path` and detected system installations. Missing or
unreadable directories produce no suggestions from that source, while other
completions continue to work.

The `rml completions <shell>` command remains available for generating static command
and flag completion scripts when dynamic argument values are not needed.
