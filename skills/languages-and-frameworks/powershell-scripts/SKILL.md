---
name: powershell-scripts
description: Write PowerShell that works in 5.1 and 7 - quoting, native commands, errors, encoding, pipelines, parameters. Use for .ps1 scripts, modules or Windows admin tasks.
---

# PowerShell scripts

Two versions exist side by side. `powershell.exe` is 5.1, is on every Windows PC and doesn't get new features. `pwsh.exe` is 7 and must be installed. Decide which one the script is for and write `#requires -Version 5.1` or `7.0` at the top. For scripts that go to other people, write for 5.1.

Only in 7: `&&`, `||`, `? :`, `??`, `?.`, `ForEach-Object -Parallel`, `ConvertFrom-Json -AsHashtable`, UTF-8 without a byte order mark as default.

## A sound beginning

```powershell
#requires -Version 5.1
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory)][ValidateScript({ Test-Path -LiteralPath $_ })][string]$Path,
    [ValidateSet('Debug', 'Release')][string]$Configuration = 'Release'
)
Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'
```

`param` must be the first statement. Resolve files next to the script with `Join-Path $PSScriptRoot 'x.json'`, because the current folder can be anything. With `SupportsShouldProcess`, wrap changes in `if ($PSCmdlet.ShouldProcess($file, 'Delete'))`, and `-WhatIf` works.

## Native programs

- They don't throw. `$ErrorActionPreference` has no effect on them. Check after each call:

```powershell
git pull
if ($LASTEXITCODE -ne 0) { throw "git pull failed with $LASTEXITCODE" }
```

- In 7.4 and later, `$PSNativeCommandUseErrorActionPreference = $true` makes them throw. Turn it off around `robocopy`, where 0 to 7 mean success.
- Pass arguments as an array: `$a = @('-m', 'my text', $file); & git commit @a`. Don't build one string, and never use `Invoke-Expression`.
- 5.1 removes embedded double quotes from arguments. `'{"a":1}'` arrives as `{a:1}`. Use a file or standard input, or escape them as `\"`. 7.3 and later pass them correctly.
- In 5.1 with `$ErrorActionPreference = 'Stop'`, redirecting `2>&1` turns harmless messages on standard error into a terminating error. Let it print, or redirect through `cmd /c`.
- `curl` and `wget` are aliases of `Invoke-WebRequest` in 5.1. Write `curl.exe`.
- `Start-Process -Wait -PassThru` returns a process with `ExitCode`. Its `-ArgumentList` joins with spaces without quoting, so quote paths yourself.

## Things that behave unexpectedly

- **A function returns everything it doesn't catch.** `$list.Add($x)` on an `ArrayList`, or `New-Item`, adds its output to your result. Send it away with `$null = ...`. `return` doesn't limit this. Use `Write-Host` or `Write-Verbose` for messages.
- **One element isn't a list.** `(Get-ChildItem *.txt)` is null, one object or an array. Write `@(Get-ChildItem *.txt).Count`. To return an array unchanged, use `return , $array`.
- **Comparing with a list filters it:** `$list -eq $null` returns the null elements. Write `$null -eq $list`.
- `-eq`, `-match`, `-contains` and hashtable keys ignore case. The exact ones are `-ceq` and `-cmatch`.
- `-contains` looks for an element, `-like` for a pattern with `*`, `-match` for a regex. `"abc" -contains "b"` is false.
- `"$obj.Name"` prints the object and then `.Name`. Write `"$($obj.Name)"`. `"$name:"` fails, and `"${name}:"` works.
- Single quotes keep everything literal. Use them unless you need variables.
- Paths with `[` or `]` need `-LiteralPath`.
- `Get-ChildItem -Filter *.htm` can also find `.html` files on drives that still create short 8.3 names. Compare `.Extension` where that matters.
- `ForEach-Object { return }` only skips an item. `break` there ends the whole script.
- A line that ends with a backtick and a space breaks silently. Use splatting: `$p = @{ Path = $a; Recurse = $true }; Copy-Item @p`.
- `Remove-Item -Recurse` on a variable that's empty can hit the wrong folder. Check it first: `if (-not $dir) { throw }`.
- `ConvertTo-Json` cuts off at depth 2. Always give `-Depth 10`. A list with one element becomes an object when piped, so use `ConvertTo-Json -InputObject @($x)`.

## Encoding

5.1 reads files without a byte order mark in the system's code page, and that includes the script itself. A `.ps1` with `é` or `–` in it must be saved as UTF-8 with a byte order mark for 5.1, or keep to ASCII. A dash copied from a web page inside a string can end the string there.

To write UTF-8 without a mark in both versions:

```powershell
[IO.File]::WriteAllText($full, $text, [Text.UTF8Encoding]::new($false))
```

.NET methods don't know PowerShell's current folder, so pass a full path. For output of native programs set `[Console]::OutputEncoding = [Text.Encoding]::UTF8` first.

## Errors

- Most cmdlet errors don't stop the script and aren't caught by `try`, unless `-ErrorAction Stop` or the setting above applies.
- In `catch`, `$_.Exception.Message` is the text, `$_.ScriptStackTrace` the place. Pass on with a bare `throw`.
- `exit 1` at the end of a failed run, since a caught error leaves the code at 0. With `-File` an uncaught error gives 1.

## Speed

`$array += $x` copies the whole array each time. Assign the loop itself: `$result = foreach ($i in $items) { ... }`. Filter early (`-Filter`, not `Where-Object`). Read large files with `[IO.File]::ReadLines($path)`. In `ForEach-Object -Parallel`, outer variables need `$using:`.

## Running and sharing

Scripts are blocked by default on client PCs. For one run: `powershell -NoProfile -ExecutionPolicy Bypass -File .\x.ps1`. Don't change the policy for the machine. Files from the internet carry a mark that `Unblock-File` removes. Ask for elevation only for the step that needs it, with `Start-Process -Verb RunAs`, and expect a new process without your variables.

## Check

Parse without running, in both versions:

```powershell
$e = $null; $null = [Management.Automation.Language.Parser]::ParseFile($full, [ref]$null, [ref]$e); $e
```

Run it from another folder, with a path that contains a space and brackets, with no matching files, and with exactly one. If `PSScriptAnalyzer` is installed, run `Invoke-ScriptAnalyzer .\x.ps1`.
