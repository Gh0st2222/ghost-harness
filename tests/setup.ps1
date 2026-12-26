# Drives the real installer window with window messages, in a folder and a registry key of its own.
#   pwsh tests\setup.ps1 <installer.exe> <scratch folder>
# Nothing here touches an installed Ghost, the start menu, or the real mouse and keyboard. The windows open on a hidden desktop:
# on the user's they would take the focus, and a key typed at that moment could press Cancel.
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Scratch)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class W {
  delegate bool P(IntPtr w, IntPtr l);
  [DllImport("user32")] static extern bool EnumWindows(P p, IntPtr l);
  [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr w, StringBuilder b, int n);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);
  [DllImport("user32")] public static extern IntPtr GetDlgItem(IntPtr w, int id);
  [DllImport("user32", CharSet=CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, StringBuilder b);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32")] public static extern bool PrintWindow(IntPtr w, IntPtr dc, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [DllImport("user32")] public static extern bool GetWindowRect(IntPtr w, out R r);
  [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct SI { public int cb; public string a, desk, title; public int x, y, w, h, cw, ch, fill, flags; public short show, r; public IntPtr r2, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr p, t; public int pid, tid; }
  [DllImport("user32", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr CreateDesktopW(string n, IntPtr d, IntPtr m, int f, uint a, IntPtr s);
  [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool CreateProcessW(string app, StringBuilder cmd, IntPtr a, IntPtr b, bool inherit, uint f, IntPtr env, string dir, ref SI s, out PI p);
  [DllImport("kernel32")] static extern IntPtr GetStdHandle(int n);
  [DllImport("kernel32")] static extern bool SetHandleInformation(IntPtr h, uint m, uint f);
  [DllImport("kernel32")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
  [DllImport("kernel32")] static extern bool GetExitCodeProcess(IntPtr h, out int c);
  public static int Hidden(string name, string cmd) {
    if (CreateDesktopW(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero) == IntPtr.Zero) throw new System.ComponentModel.Win32Exception();
    var s = new SI { desk = name, flags = 0x100, i = GetStdHandle(-10), o = GetStdHandle(-11), e = GetStdHandle(-12) }; s.cb = Marshal.SizeOf(s);
    foreach (var h in new[] { s.i, s.o, s.e }) SetHandleInformation(h, 1, 1);
    PI p; if (!CreateProcessW(null, new StringBuilder(cmd), IntPtr.Zero, IntPtr.Zero, true, 0x08000000, IntPtr.Zero, null, ref s, out p)) throw new System.ComponentModel.Win32Exception();
    WaitForSingleObject(p.p, 0xFFFFFFFF); int c; GetExitCodeProcess(p.p, out c); return c;
  }
  public static IntPtr Find(uint pid) {
    IntPtr f = IntPtr.Zero;
    EnumWindows((w, l) => { uint p; GetWindowThreadProcessId(w, out p); var b = new StringBuilder(99); GetClassName(w, b, 99);
      if (b.ToString() == "GhostSetup" && (pid == 0 || p == pid)) { f = w; return false; } return true; }, IntPtr.Zero);
    return f;
  }
  public static string Text(IntPtr w) { var b = new StringBuilder(2000); SendMessage(w, 13, (IntPtr)2000, b); return b.ToString(); }
}
'@
if (-not $env:GHOST_SETUP_DESK) {
  $env:GHOST_SETUP_DESK = "GhostSetup$PID"
  exit [W]::Hidden($env:GHOST_SETUP_DESK, "`"$((Get-Process -Id $PID).Path)`" -NoProfile -File `"$PSCommandPath`" `"$Setup`" `"$Scratch`"")
}
[void][W]::SetThreadDpiAwarenessContext([IntPtr]-4)
$ids = @{ act = 1; other = 2; folder = 3; box = 4; title = 10; body = 11; path = 12; note = 13 }
New-Item -ItemType Directory -Force $Scratch | Out-Null
$root = Join-Path (Resolve-Path $Scratch) 'pc'
$env:GHOST_SETUP_TEST = $root
$key = 'HKCU:\Software\GhostSetupTest\' + ($root -replace '[^A-Za-z0-9]', '')
$un = "$key\Microsoft\Windows\CurrentVersion\Uninstall\Ghost"
$dir = "$root\Local\Ghost"
$script:win = [IntPtr]::Zero; $script:n = 0

function Check($what, $ok) { if (-not $ok) { throw "FAILED: $what" }; Write-Host "ok  $what" }
function Text($c) { $h = [W]::GetDlgItem($win, $ids[$c]); if ([W]::IsWindowVisible($h)) { [W]::Text($h) } else { '' } }
function Until($what, [scriptblock]$ok, $s = 40) { $end = (Get-Date).AddSeconds($s); while (-not (& $ok)) { if ((Get-Date) -gt $end) { throw "FAILED: waited for $what, the window says: $(Text title) / $(Text body)" }; Start-Sleep -Milliseconds 40 } }
function Press($c) { [void][W]::PostMessage([W]::GetDlgItem($win, $ids[$c]), 0xF5, 0, 0) }
function Open($file, $more) {
  $a = @{ FilePath = $file; PassThru = $true }; if ($more) { $a.ArgumentList = $more }
  $script:p = Start-Process @a
  Until 'the window' { $script:win = [W]::Find($p.Id); $win -ne [IntPtr]::Zero -and (Text title) } 15
}
function Shot($name) {
  $r = New-Object W+R; [void][W]::GetWindowRect($win, [ref]$r)
  $b = New-Object Drawing.Bitmap ($r.Rt - $r.L), ($r.B - $r.T)
  $g = [Drawing.Graphics]::FromImage($b); $dc = $g.GetHdc(); [void][W]::PrintWindow($win, $dc, 2); $g.ReleaseHdc($dc)
  $script:n++; $b.Save("$Scratch\$('{0:00}' -f $n)-$name.png"); $g.Dispose(); $b.Dispose()
}
function Files($d) { if (Test-Path $d) { @(Get-ChildItem $d -Recurse -File).Count } else { 0 } }

try {
  Remove-Item $root, $key -Recurse -Force -ErrorAction SilentlyContinue
  # ---- a new installation
  Open $Setup
  Check 'offers to install' ((Text title) -eq 'Install Ghost' -and (Text path) -eq $dir -and (Text act) -eq 'Install')
  Start-Sleep -Milliseconds 250; Shot 'install'
  Press act
  Until 'progress' { (Text title) -eq 'Installing Ghost' }
  Start-Sleep -Milliseconds 500; Shot 'installing'
  Until 'the end' { (Text title) -eq 'Ghost is ready' }
  Start-Sleep -Milliseconds 400; Shot 'ready'
  Check 'the files are there' ((Test-Path "$dir\ghost-app.exe") -and (Test-Path "$dir\cli\ghost.exe") -and (Test-Path "$dir\skills\INDEX.md") -and (Test-Path "$dir\uninstall.exe"))
  Check 'the shortcuts are there' ((Test-Path "$root\Programs\Ghost.lnk") -and (Test-Path "$root\Desktop\Ghost.lnk"))
  $r = Get-ItemProperty $un
  Check "Windows lists version $($r.DisplayVersion), $([int]($r.EstimatedSize / 1024)) MB" ($r.DisplayName -eq 'Ghost' -and $r.InstallLocation -eq "`"$dir`"" -and $r.EstimatedSize -gt 10000)
  Press other; Check 'closes' ($p.WaitForExit(5000) -and $p.ExitCode -eq 0)

  # ---- over an older version, while a program from its folder still runs
  $count = Files $dir
  Set-ItemProperty $un DisplayVersion '0.1.1'
  Set-Content "$dir\skills\INDEX.md" 'old'
  Remove-Item "$root\Desktop\Ghost.lnk"
  Copy-Item C:\Windows\System32\waitfor.exe "$dir\busy.exe"
  $busy = Start-Process "$dir\busy.exe" "/T 60 GhostSetupBusy$PID" -PassThru -WindowStyle Hidden
  Open $Setup
  Check 'offers to update' ((Text title) -like 'Update Ghost to *' -and (Text body) -like '*0.1.1*' -and -not (Text folder))
  Start-Sleep -Milliseconds 250; Shot 'update'
  Press act
  Until 'the question' { (Text title) -eq 'Ghost is open' }
  Start-Sleep -Milliseconds 250; Shot 'open'
  $busy.Kill(); $busy.WaitForExit()
  Until 'the end' { (Text title) -like 'Ghost is now *' }
  Check 'goes on by itself once it is closed' ((Get-Content "$dir\skills\INDEX.md" -TotalCount 1) -ne 'old')
  Remove-Item "$dir\busy.exe"
  Check 'no file is left over' ((Files $dir) -eq $count)
  Check 'no shortcut that was removed comes back' (-not (Test-Path "$root\Desktop\Ghost.lnk"))
  Press other; [void]$p.WaitForExit(5000)

  # ---- a file that is held open
  $hold = [IO.File]::Open("$dir\cli\ghost.exe", 'Open', 'Read', 'None')
  Open $Setup
  Check 'offers to repair' ((Text title) -eq 'Install Ghost again')
  Press act
  Until 'the message' { (Text title) -eq "Ghost wasn't updated" }
  Start-Sleep -Milliseconds 250; Shot 'failed'
  Check 'says which file' ((Text body) -like '*cli*in use*' -and (Text note))
  $hold.Close()
  Check 'the old version is whole' ((Files $dir) -eq $count)
  Press act
  Until 'the second try' { (Text title) -like 'Ghost is now *' }
  Press other; [void]$p.WaitForExit(5000)

  # ---- cancelling
  Open $Setup; Press act; Until 'progress' { (Text title) -eq 'Updating Ghost' }; Press other
  Until 'the start again' { (Text title) -eq 'Install Ghost again' }
  Check 'cancelling changes nothing' ((Files $dir) -eq $count)
  [void][W]::PostMessage($win, 0x10, 0, 0); [void]$p.WaitForExit(5000)

  # ---- with the keyboard
  Open $Setup
  $h = [W]::GetDlgItem($win, 1)
  [void][W]::PostMessage($h, 0x100, 9, 0); Start-Sleep -Milliseconds 400; Shot 'keyboard'
  [void][W]::PostMessage([W]::GetDlgItem($win, 2), 0x100, 27, 0)
  Check 'Esc closes it' ($p.WaitForExit(5000))

  # ---- over a Ghost that the installers up to 0.1.2 put there: no list of files, another uninstaller
  Remove-Item "$dir\files.txt", "$dir\ghost.png", "$dir\LICENSE.md", "$dir\font-licence.txt"
  Set-Content "$dir\uninstall.exe" 'the old one'
  Set-ItemProperty $un DisplayVersion '0.1.2'; Set-ItemProperty $un Publisher 'ghost'
  Remove-ItemProperty $un QuietUninstallString
  Open $Setup; Check 'sees the old installation' ((Text body) -like '*0.1.2*'); Press act
  Until 'the end' { (Text title) -like 'Ghost is now *' }
  Check 'takes over from the old installer' ((Files $dir) -eq $count -and (Get-Item "$dir\uninstall.exe").Length -gt 100000 -and (Get-ItemProperty $un).QuietUninstallString)
  Press other; [void]$p.WaitForExit(5000)

  # ---- without a window
  $q = Start-Process $Setup '/S' -PassThru -Wait
  Check 'installs quietly' ($q.ExitCode -eq 0 -and (Files $dir) -eq $count)

  # ---- removing
  Set-Content "$root\Home\settings.json" '{}'
  $u = Start-Process "$dir\uninstall.exe" -PassThru; [void]$u.WaitForExit(9000)
  $script:p = $null
  Until 'the uninstaller' { $script:win = [W]::Find(0); $win -ne [IntPtr]::Zero -and (Text title) -eq 'Remove Ghost' } 15
  Check 'keeps the data unless told' ([W]::SendMessage([W]::GetDlgItem($win, 4), 0xF0, 0, 0) -eq 0)
  Start-Sleep -Milliseconds 250; Shot 'remove'
  Press act
  Until 'the end' { (Text title) -eq 'Ghost is removed' }
  Start-Sleep -Milliseconds 300; Shot 'removed'
  Press other
  Check 'everything of Ghost is gone' (-not (Test-Path $dir) -and -not (Test-Path $un) -and -not (Test-Path "$root\Programs\Ghost.lnk"))
  Check 'the sessions and settings are not' (Test-Path "$root\Home\settings.json")
  Write-Host 'setup: all right'
} finally {
  if ($p -and -not $p.HasExited) { $p.Kill() }
  if ($busy -and -not $busy.HasExited) { $busy.Kill() }
  Remove-Item $key -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
}
