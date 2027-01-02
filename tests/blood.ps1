# The window in Blood, started the way a user does: through ghost-app.exe, out of the folder the installer fills.
#   pwsh tests\blood.ps1 <installed folder> <scratch folder>
# It opens on a hidden desktop and is driven with window messages, so your screen, mouse and keyboard stay yours. A scripted model answers.
param([Parameter(Mandatory)][string]$App, [Parameter(Mandatory)][string]$Scratch)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Collections.Generic; using System.Text; using System.Runtime.InteropServices;
public static class B {
  delegate bool P(IntPtr w, IntPtr l);
  [DllImport("user32")] static extern bool EnumDesktopWindows(IntPtr d, P p, IntPtr l);
  [DllImport("user32")] static extern IntPtr GetThreadDesktop(uint t);
  [DllImport("kernel32")] static extern uint GetCurrentThreadId();
  [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr w, StringBuilder b, int n);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint p);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr w);
  [DllImport("user32")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32")] public static extern bool PrintWindow(IntPtr w, IntPtr dc, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [DllImport("user32")] public static extern bool GetClientRect(IntPtr w, out R r);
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
  // Visible windows on this desktop that belong to one of these processes, as class and handle.
  public static List<KeyValuePair<string, IntPtr>> All(uint[] pids) {
    var l = new List<KeyValuePair<string, IntPtr>>();
    EnumDesktopWindows(GetThreadDesktop(GetCurrentThreadId()), (w, _) => { uint p; GetWindowThreadProcessId(w, out p); if (IsWindowVisible(w) && Array.IndexOf(pids, p) >= 0) { var b = new StringBuilder(99); GetClassName(w, b, 99); l.Add(new KeyValuePair<string, IntPtr>(b.ToString(), w)); } return true; }, IntPtr.Zero);
    return l;
  }
}
'@
if (-not $env:GHOST_BLOOD_DESK) {
  $env:GHOST_BLOOD_DESK = "GhostBlood$PID"
  exit [B]::Hidden($env:GHOST_BLOOD_DESK, "`"$((Get-Process -Id $PID).Path)`" -NoProfile -File `"$PSCommandPath`" `"$App`" `"$Scratch`"")
}
[void][B]::SetThreadDpiAwarenessContext([IntPtr]-4)
$Scratch = (New-Item -ItemType Directory -Force $Scratch).FullName
if ((Get-ChildItem $Scratch -Force) -and -not (Test-Path "$Scratch\.ghost-test")) { Write-Output "$Scratch holds other files. Choose an empty folder."; exit 2 }
Get-ChildItem $Scratch -Force | Remove-Item -Recurse -Force
New-Item -ItemType File "$Scratch\.ghost-test" | Out-Null
# A copy, because some files are taken away below.
$dir = "$Scratch\Ghost"; Copy-Item -Recurse $App $dir; $dir = (Get-Item $dir).FullName
$data = "$Scratch\home"; $project = "$Scratch\tide-clock"
New-Item -ItemType Directory $data, $project | Out-Null
Set-Content "$project\notes.txt" 'hello from notes'
$port = 9881
$env:GHOST_HOME = $data; $env:GHOST_QUIET = '1'; $env:GHOST_YOUR_BROWSER = 'none'; $env:GHOST_API_KEY = 'test-key'; $env:GHOST_BASE_URL = "http://127.0.0.1:$port"
$env:GHOST_SEARCH_URL = "http://127.0.0.1:$port/web"; $env:GHOST_PRO_URL = "http://127.0.0.1:$port/pro"; $env:GHOST_UPDATES = "http://127.0.0.1:$port/none"; $env:WEBVIEW2_USER_DATA_FOLDER = "$Scratch\webview"
function Settings($more) { @{ notify = $false; recent_projects = @($project) } + $more | ConvertTo-Json | Set-Content "$data\settings.json" }
function Ours($names = @('ghost-app', 'ghost-ui', 'ghost-bridge')) { @(Get-Process $names -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$dir\*" }) }
function Windows { $p = Ours; if ($p.Count) { @([B]::All([uint32[]]$p.Id) | ForEach-Object { [pscustomobject]@{ kind = if ($_.Key -eq 'BloodUiWindowClass') { 'blood' } elseif ($_.Key -eq 'Tauri Window') { 'web' } else { 'other' }; h = $_.Value } } | Where-Object kind -ne 'other') } else { @() } }
function Until($what, $seconds = 20) { $end = (Get-Date).AddSeconds($seconds); while ((Get-Date) -lt $end) { if (& $what) { return $true }; Start-Sleep -Milliseconds 80 }; $false }
function Check($name, $ok) { Write-Output "$(if ($ok) { 'ok   ' } else { $script:bad++; 'FAIL ' })$name" }
function Open { Start-Process "$dir\ghost-app.exe" -WorkingDirectory $project -PassThru }
function Shot($name) {
  $h = @(Windows)[0].h; $r = New-Object B+R; [void][B]::GetClientRect($h, [ref]$r)
  $b = New-Object Drawing.Bitmap $r.Rt, $r.B; $g = [Drawing.Graphics]::FromImage($b); $dc = $g.GetHdc(); [void][B]::PrintWindow($h, $dc, 3); $g.ReleaseHdc($dc); $b.Save("$Scratch\$name.png")
  $seen = @{}; for ($x = 0; $x -lt $b.Width; $x += 9) { for ($y = 0; $y -lt $b.Height; $y += 9) { $seen[$b.GetPixel($x, $y).ToArgb()] = 1 } }; $g.Dispose(); $b.Dispose(); $seen.Count
}
function Shut { foreach ($w in Windows) { [void][B]::PostMessage($w.h, 0x10, 0, 0) }; $null = Until { -not (Ours) } 12; Ours | Stop-Process -Force; Start-Sleep -Milliseconds 300 }
function Log { (Get-ChildItem "$data\sessions" -Recurse -Filter log.jsonl -ErrorAction SilentlyContinue | Get-Content -Raw -Encoding UTF8) -join "`n" }
$script:bad = 0
$model = Start-Process node -ArgumentList 'tests/fake-model.mjs', $port -WorkingDirectory (Split-Path $PSScriptRoot) -PassThru -WindowStyle Hidden
try {
  Settings @{}
  $clock = [Diagnostics.Stopwatch]::StartNew(); $first = Open
  Check 'a start opens the window in Blood' (Until { @(Windows).kind -eq 'blood' })
  Write-Output "     after $($clock.ElapsedMilliseconds) ms"
  Check 'and the program that opened it ends' (Until { -not (Ours 'ghost-app') } 5)
  Start-Sleep 1; Check 'something is drawn in it' ((Shot '1-start') -gt 12)
  foreach ($i in 1..2) { $null = Open }
  Start-Sleep 2; Check 'two more starts bring no second window' (@(Windows).Count -eq 1 -and (Ours 'ghost-ui').Count -eq 1 -and -not (Ours 'ghost-app'))
  $h = @(Windows)[0].h
  foreach ($c in '[build] Look at the notes'.ToCharArray()) { [void][B]::PostMessage($h, 0x102, [int]$c, 1); Start-Sleep -Milliseconds 8 }
  [void][B]::PostMessage($h, 0x100, 13, 1); [void][B]::PostMessage($h, 0x101, 13, 1)
  Check 'a message typed into it reaches Ghost, and work is done' ((Until { (Log) -match 'Look at the notes' }) -and (Until { (Log) -match '"type":"turn"' } 40))
  Start-Sleep 2; $null = Shot '2-answer'
  foreach ($w in Windows) { [void][B]::PostMessage($w.h, 0x10, 0, 0) }
  # The engine gives itself 15 seconds.
  Check 'closing it ends its engine too' (Until { -not (Ours) } 18); Shut
  Settings @{ window = 'web' }; $null = Open
  Check 'whoever chose the earlier window gets it' ((Until { @(Windows).kind -eq 'web' }) -and -not (Ours 'ghost-ui')); Shut
  Settings @{ theme = 'glass'; looks = 1 }; $null = Open
  Check 'Glass opens in the Blood window too' ((Until { @(Windows).kind -eq 'blood' }) -and (Until { -not (Ours 'ghost-app') } 5)); Shut
  Settings @{}; Copy-Item "$env:SystemRoot\System32\whoami.exe" "$dir\ghost-ui.exe" -Force; $null = Open
  Check 'if the new one ends at once, the earlier one opens' (Until { @(Windows).kind -eq 'web' } 30); Shut
  Remove-Item "$dir\ghost-ui.exe"; $null = Open
  Check 'and also if it is missing' (Until { @(Windows).kind -eq 'web' } 30); Shut
} catch { Check $_ $false }
finally { Ours | Stop-Process -Force; if (-not $model.HasExited) { $model.Kill() } }
Write-Output "$script:bad problems"; exit [int]($script:bad -gt 0)
