---
name: windows-background-tasks
description: Run programs without a user - Windows services, Task Scheduler, accounts, recovery, logs. Use for a script that must run at boot, on a schedule or keep running.
---

# Programs that run without a user

## Task or service?

| Need | Use |
|---|---|
| At a time, at start-up, at sign-in, on an event, and then finished | Task Scheduler |
| Always running, independent of who's signed in, restarted after a crash | Service |
| Needs to show a window or tray icon | Neither. Autostart in the user's session |
| Every few seconds | A service with its own timer, not a task |

A task is right in most cases, and needs no special program. Creating either changes the user's system. Show the command and get agreement, unless they asked for exactly that.

## Scheduled task

```powershell
$action = New-ScheduledTaskAction -Execute 'C:\Program Files\PowerShell\7\pwsh.exe' `
  -Argument '-NoProfile -NonInteractive -ExecutionPolicy Bypass -File "C:\Jobs\backup.ps1"' -WorkingDirectory 'C:\Jobs'
$trigger = New-ScheduledTaskTrigger -Daily -At 03:00
$settings = New-ScheduledTaskSettingsSet -StartWhenAvailable -MultipleInstances IgnoreNew `
  -ExecutionTimeLimit (New-TimeSpan -Hours 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
  -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 5)
$principal = New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType S4U -RunLevel Limited
Register-ScheduledTask -TaskPath '\Example\' -TaskName 'Backup' -Action $action -Trigger $trigger -Settings $settings -Principal $principal
```

The defaults cause most surprises: a missed time isn't made up for (`-StartWhenAvailable`), it doesn't start on battery, and it's stopped after three days.

- `-LogonType S4U` runs without anyone signed in and without a stored password, but has no access to network shares or to secrets protected for the user. Registering it needs admin rights. If the job writes to a share, use an account with a stored password (`-LogonType Password`), and let the user enter it. `Interactive` runs only while the user is signed in, and shows windows.
- `pwsh` flashes up a black window even with `-WindowStyle Hidden`. With S4U nothing is visible.
- Every 5 minutes: `New-ScheduledTaskTrigger -Once -At (Get-Date) -RepetitionInterval (New-TimeSpan -Minutes 5)`.

Look at the result:

```powershell
Get-ScheduledTaskInfo -TaskPath '\Example\' -TaskName 'Backup' | Format-List LastRunTime, LastTaskResult, NextRunTime
'0x{0:X}' -f (Get-ScheduledTaskInfo -TaskPath '\Example\' -TaskName 'Backup').LastTaskResult
```

| Result | Meaning |
|---|---|
| 0x0 | Exit code 0. Whether it did its work is another question |
| 0x1 | The program ended with 1. Often wrong folder or argument |
| 0x2 | File not found: path without quotes, or a mapped drive |
| 0x41301 | Running now |
| 0x41303 | Hasn't run yet |
| 0x41306 | Ended by the user or the time limit |
| 0x800710E0 | Refused: conditions not met, or already running |

## "Works by hand, not as a task"

The surroundings differ. Go through this list:

1. **Folder:** starts in `C:\Windows\System32`. Use full paths, or `$PSScriptRoot`.
2. **PATH and variables** of your shell are missing, as is the PowerShell profile. Full path to every program.
3. **Mapped drives** (`Z:`) belong to your session. Use `\\server\share`.
4. **Account:** another `%APPDATA%`, other rights, other keys in the credential store, no `HKCU` of yours.
5. **Someone is asked:** a dialog, a confirmation, a password prompt. It waits forever, unseen.
6. **Office and browsers** need a desktop, and aren't meant to run without one.

Reproduce it instead of guessing: register the same task with a trigger in one minute, and let it write `whoami`, `Get-Location`, `$env:PATH` and the error to a file.

## A script that can be trusted

```powershell
$ErrorActionPreference = 'Stop'
$log = Join-Path $PSScriptRoot "logs\backup-$(Get-Date -Format yyyy-MM-dd).log"
New-Item -ItemType Directory -Force (Split-Path $log) | Out-Null
Start-Transcript -Path $log -Append | Out-Null
$code = 0
try {
  robocopy D:\Data E:\Backup\Data /E /R:2 /W:5 /NP
  if ($LASTEXITCODE -ge 8) { throw "robocopy failed with $LASTEXITCODE" }
  Set-Content (Join-Path $PSScriptRoot 'last-success.txt') (Get-Date -Format o)
} catch {
  Write-Output "FAILED: $_"
  $code = 1
} finally {
  Stop-Transcript | Out-Null
}
Get-ChildItem (Split-Path $log) -Filter *.log | Where-Object LastWriteTime -lt (Get-Date).AddDays(-30) | Remove-Item
exit $code
```

Nobody sees a task fail. So arrange a message on failure, and a check somewhere else that `last-success.txt` isn't too old.

## Service

Write one with the framework's support: .NET Worker with `builder.Services.AddWindowsService()`, `windows-service` in Rust, `golang.org/x/sys/windows/svc`, `pywin32` in Python. Any other program needs a wrapper such as WinSW (NSSM hasn't been maintained for years). `sc.exe create` with an ordinary program ends in error 1053, because it doesn't answer the service manager within 30 seconds.

```powershell
New-Service -Name ExampleSync -BinaryPathName '"C:\Program Files\Example\sync.exe"' -DisplayName 'Example Sync' -StartupType Automatic
sc.exe config ExampleSync obj= "NT SERVICE\ExampleSync"
sc.exe failure ExampleSync reset= 86400 actions= restart/5000/restart/30000/restart/300000
sc.exe failureflag ExampleSync 1
sc.exe description ExampleSync "Copies finished orders to the archive."
```

- **Quotes around the path.** Without them `C:\Program.exe` could be started in its place, a known way to gain rights. For `sc.exe` the space after `=` is required.
- **Account:** a virtual account (`NT SERVICE\Name`) or `LocalService`. Not `LocalSystem`, which may do anything. Give the account rights only to the folders it needs: `icacls C:\ProgramData\Example /grant "NT SERVICE\ExampleSync:(OI)(CI)M"`.
- The program's folder must not be writable for normal users.
- `failureflag 1` makes the recovery apply also when it stops with an error, and not only on a crash. In .NET exit with a code other than 0, or Windows considers it a normal stop.
- `delayed-auto` if it isn't needed right after booting. Don't assume that the network is ready. Try again.
- **Stopping:** answer at once, finish in a few seconds. At shutdown Windows gives about 5 seconds for all.
- Services live in session 0. No windows, no notifications. For an interface write a second program in the user's session and talk through a named pipe, with rights set on the pipe and every message checked.
- Data goes to `C:\ProgramData\Example`, logs to a rotating file or the event log.

Let the program also run in a console, with a switch, for debugging.

Service doesn't start: `Get-WinEvent -FilterHashtable @{LogName='System'; ProviderName='Service Control Manager'} -MaxEvents 5`. Error 5 is missing rights on the file, 1069 a wrong password, 2 a wrong path, and 1053 a program that isn't a service or hangs at the start.

## Check

- Start it by its trigger, not by hand, with the user signed out. Read log and result.
- Restart the computer (ask first), and see whether it runs before someone signs in.
- End the process: the service comes back after 5 seconds.
- Take away the network or target. It reports the failure with a code other than 0.
- Remove it again with `Unregister-ScheduledTask` or `sc.exe delete`, and give the user this command.
