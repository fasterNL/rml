# Shell completions

`rml completions <shell>` prints the shell integration needed for dynamic completions,
including installed Minecraft version IDs and installed shader names.

## Fish

Install the Fish integration with:

```fish
mkdir -p ~/.config/fish/completions
printf '%s\n' 'COMPLETE=fish rml | source' > ~/.config/fish/completions/rml.fish
```

The same line is printed by `rml completions fish`.

Restart Fish or reload the file with `source ~/.config/fish/completions/rml.fish`.
This registration is exclusive, so Fish offers values returned by `rml` instead of
falling back to filesystem paths.

## Bash

Add the output of `rml completions bash` to `~/.bashrc`:

```bash
source <(COMPLETE=bash rml)
```

## Zsh

Add the output of `rml completions zsh` to `~/.zshrc`:

```zsh
source <(COMPLETE=zsh rml)
```

## PowerShell

Install the PowerShell integration with:

```powershell
New-Item -ItemType Directory -Force (Split-Path $PROFILE)
rml completions powershell | Add-Content $PROFILE
```

It adds this line to the profile:

```powershell
$env:COMPLETE = 'powershell'; rml | Out-String | Invoke-Expression; Remove-Item Env:\COMPLETE
```

By default Windows PowerShell 5.1 does not run the profile, see [execution policies](https://learn.microsoft.com/powershell/module/microsoft.powershell.core/about/about_execution_policies). To try the completion in the open window only, enter the line there.

The `COMPLETE=...` integration runs the installed `rml` binary when the shell
requests completions. It suggests installed Minecraft version IDs for `run`, `verify`,
mod loader commands and Modrinth filters; Modrinth loader filters suggest supported
loader tags. It also suggests installed shader pack names for `rml resman shaders info`
and Java runtime names for `run --java`. Minecraft versions and shader packs come from
the configured game directories; Java runtime names come from `runtime_path` and
detected system installations. Missing or unreadable directories produce no suggestions
from that source, while other completions continue to work.

Commands themselves, such as [`rml tui`](tui.md), are completed like any other.
