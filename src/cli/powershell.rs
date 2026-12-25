//! Tab completion in PowerShell. The script of clap_complete does not fit: Windows
//! PowerShell 5.1 drops the empty word after a space, names with spaces come without
//! quotes, those outside ASCII garbled, and the typed line is run to split it.

use std::ffi::OsString;
use std::io::{Result, Write};
use std::path::Path;

use clap_complete::env::{Bash, Elvish, EnvCompleter, Fish, Powershell, Shells, Zsh};

pub(crate) const SHELLS: Shells<'static> = Shells(&[&Bash, &Elvish, &Fish, &OwnPowershell, &Zsh]);

/// Which word is completed; one behind the last if nothing is typed after a space.
const INDEX: &str = "_CLAP_COMPLETE_INDEX";

struct OwnPowershell;

impl EnvCompleter for OwnPowershell {
    fn name(&self) -> &'static str {
        Powershell.name()
    }

    fn is(&self, name: &str) -> bool {
        Powershell.is(name)
    }

    fn write_registration(
        &self,
        var: &str,
        _name: &str,
        bin: &str,
        _completer: &str,
        buf: &mut dyn Write,
    ) -> Result<()> {
        let script = SCRIPT.replace("BIN", bin).replace("INDEX", INDEX);
        buf.write_all(script.replace("VAR", var).as_bytes())
    }

    fn write_complete(
        &self,
        cmd: &mut clap::Command,
        mut args: Vec<OsString>,
        current_dir: Option<&Path>,
        buf: &mut dyn Write,
    ) -> Result<()> {
        let index = std::env::var(INDEX).ok().and_then(|i| i.parse().ok());
        if index.is_some_and(|index: usize| index >= args.len()) {
            args.push(OsString::new());
        }
        Powershell.write_complete(cmd, args, current_dir, buf)
    }
}

// The program is found by what was typed: a path written here would be garbled too
const SCRIPT: &str = r#"
Register-ArgumentCompleter -Native -CommandName 'BIN' -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)

    $words = @(foreach ($word in $commandAst.CommandElements) {
        $left = $cursorPosition - $word.Extent.StartOffset
        if ($left -le 0) { break }
        if ($left -lt $word.Extent.Text.Length) {
            $word.Extent.Text.Substring(0, $left) -replace '^[''"]'
        } elseif ($word -is [System.Management.Automation.Language.StringConstantExpressionAst]) {
            $word.Value
        } else {
            $word.Extent.Text
        }
    })
    $index = $words.Count
    # Of `a,b` and `-a:b` only the end is replaced
    $kept = ''
    if ($wordToComplete -ne '') {
        $index -= 1
        $last = $words[$index]
        if ($last.EndsWith($wordToComplete)) {
            $kept = $last.Substring(0, $last.Length - $wordToComplete.Length)
        }
    }
    # Not a script or a function of this name
    $program = $ExecutionContext.InvokeCommand.GetCommand($words[0], 'Application')
    if (-not $program) { return }

    $var, $oldIndex, $encoding = $env:VAR, $env:INDEX, [Console]::OutputEncoding
    try {
        $env:VAR = 'powershell'
        $env:INDEX = $index
        # Fails without a console
        try { [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false } catch {}
        $found = & $program -- @words
    } finally {
        $env:VAR = $var
        $env:INDEX = $oldIndex
        try { [Console]::OutputEncoding = $encoding } catch {}
    }
    foreach ($line in $found) {
        $value, $help = $line -split "`t", 2
        if (-not $help) { $help = $value }
        if ($kept -and $value.StartsWith($kept)) { $value = $value.Substring($kept.Length) }
        $text = $value
        if ($value -match '[^\w./:\\=+-]') {
            $text = "'" + [System.Management.Automation.Language.CodeGeneration]::EscapeSingleQuotedStringContent($value) + "'"
        }
        [System.Management.Automation.CompletionResult]::new($text, $value, 'ParameterValue', $help)
    }
}
"#;
