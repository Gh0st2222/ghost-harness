# Lists the processes that hold a file open, using the Windows Restart Manager.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File who-locks.ps1 "C:\path\file"
param([Parameter(Mandatory)][string[]]$Path)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class FileLocks {
    [StructLayout(LayoutKind.Sequential)]
    struct UniqueProcess { public int Id; public System.Runtime.InteropServices.ComTypes.FILETIME Start; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct ProcessInfo {
        public UniqueProcess Process;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string AppName;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string ServiceName;
        public int AppType; public uint AppStatus; public uint SessionId;
        [MarshalAs(UnmanagedType.Bool)] public bool Restartable;
    }

    [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)]
    static extern int RmStartSession(out uint session, int flags, System.Text.StringBuilder key);
    [DllImport("rstrtmgr.dll", CharSet = CharSet.Unicode)]
    static extern int RmRegisterResources(uint session, uint files, string[] names, uint apps, IntPtr a, uint services, IntPtr s);
    [DllImport("rstrtmgr.dll")]
    static extern int RmGetList(uint session, out uint needed, ref uint count, [In, Out] ProcessInfo[] list, out uint reasons);
    [DllImport("rstrtmgr.dll")]
    static extern int RmEndSession(uint session);

    static void Check(int code) { if (code != 0) throw new Win32Exception(code); }

    public static int[] Holders(string path) {
        uint session;
        Check(RmStartSession(out session, 0, new System.Text.StringBuilder(33)));
        try {
            Check(RmRegisterResources(session, 1, new[] { path }, 0, IntPtr.Zero, 0, IntPtr.Zero));
            uint needed, count = 0, reasons;
            ProcessInfo[] list = null;
            int code;
            // 234 means the list grew since the last call, so ask again with more room.
            while ((code = RmGetList(session, out needed, ref count, list, out reasons)) == 234) {
                count = needed + 4;
                list = new ProcessInfo[count];
            }
            Check(code);
            var ids = new List<int>();
            for (int i = 0; i < count; i++) ids.Add(list[i].Process.Id);
            return ids.ToArray();
        } finally { RmEndSession(session); }
    }
}
'@

foreach ($item in $Path) {
    $full = (Resolve-Path -LiteralPath $item).ProviderPath
    if (Test-Path -LiteralPath $full -PathType Container) { Write-Warning "$full is a folder; only files can be checked"; continue }
    $ids = [FileLocks]::Holders($full)
    if (-not $ids) { "free: $full"; continue }
    foreach ($id in $ids) {
        $process = Get-Process -Id $id -ErrorAction SilentlyContinue
        [pscustomobject]@{ File = $full; Id = $id; Name = $process.ProcessName; Program = $process.Path }
    }
}
