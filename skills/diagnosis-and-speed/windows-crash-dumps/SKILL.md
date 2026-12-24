---
name: windows-crash-dumps
description: Capture and read Windows crash dumps for native and .NET programs with WinDbg or cdb. Use for access violations, 0xC0000005, silent exits and crashes on a customer's PC.
---

# Reading Windows crash dumps

## Is there already some evidence?

```powershell
Get-WinEvent -FilterHashtable @{ LogName='Application'; ProviderName='Application Error','.NET Runtime','Windows Error Reporting'; StartTime=(Get-Date).AddDays(-3) } -ErrorAction SilentlyContinue |
  Select-Object -First 10 TimeCreated, ProviderName, Message | Format-List
Get-ChildItem "$env:LOCALAPPDATA\CrashDumps" -ErrorAction SilentlyContinue
```

The Application Error entry gives the exception code, the faulting module and the offset. For .NET the entry from `.NET Runtime` holds the managed stack, which is often all you need.

| Code | Meaning | First thought |
|---|---|---|
| `0xC0000005` | Access violation | Null, freed or overrun memory. The address says which, see below |
| `0xC0000374` | Heap corruption detected | The damage happened earlier, elsewhere. Go to page heap |
| `0xC0000409` | Fail fast, including stack cookie checks and `abort` | Subcode 7 is `abort`: uncaught C++ exception, or `std::terminate`. A Rust build with `panic=abort` also ends here |
| `0xC00000FD` | Stack overflow | Endless recursion or a huge local array |
| `0xE06D7363` | C++ exception nobody caught | Type and message are in the dump |
| `0xE0434352` | .NET exception nobody caught | Read the event log |
| `0xC0000135` | A DLL wasn't found | Missing runtime. Compare with a clean PC |
| `0xC0000142` | A DLL failed to initialise | |
| `0xC000001D` | Illegal instruction | Built for a newer CPU, for example AVX |

PowerShell shows them as negative numbers: `-1073741819` is `0xC0000005`. Convert with `'0x{0:X8}' -f $LASTEXITCODE`.

A program that vanishes with a normal exit code and no event entry didn't crash. Look for a call to `exit`, a closed console, or someone killing it.

## Get a dump

- **It's still there, hung or showing an error:** Task Manager, Details, right click, "Create memory dump file". For a 32-bit program use `C:\Windows\SysWOW64\taskmgr.exe`.
- **At the next crash:** Windows can store dumps by itself. This needs admin rights and changes the system, so ask first:

```powershell
$k = 'HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\app.exe'
New-Item $k -Force | Out-Null
New-ItemProperty $k DumpType -Value 2 -PropertyType DWord -Force | Out-Null    # 2 = full
New-ItemProperty $k DumpFolder -Value 'C:\Dumps' -PropertyType ExpandString -Force | Out-Null
```

- **On a customer's PC:** `procdump -accepteula -ma -e app.exe C:\Dumps` from Sysinternals. `-ma` writes everything, `-e` waits for an unhandled exception. For .NET without admin rights, set the environment variables `DOTNET_DbgEnableMiniDump=1`, `DOTNET_DbgMiniDumpType=4` and `DOTNET_DbgMiniDumpName=C:\Dumps\%p.dmp`.

A full dump contains everything in memory, including passwords and documents. Tell the user, don't upload it anywhere, and delete it at the end.

## Symbols

Without the `.pdb` files of exactly that build, the stack is worthless. Keep them for each release, together with the `.exe`. Rebuilding the same source doesn't give matching symbols.

```
cdb -z C:\Dumps\app.dmp -y "srv*C:\Symbols*https://msdl.microsoft.com/download/symbols;C:\builds\1.4.2" -c ".ecxr; k; !analyze -v; q" > report.txt
```

`cdb` comes with the Debugging Tools for Windows, part of the Windows SDK. The WinDbg app from the Microsoft Store takes the same commands. `lmvm app` shows version and time stamp of the module and whether the symbols fit. When they don't, use `!sym noisy` and `.reload /f app.exe`.

Signs of missing symbols: `app+0x1a2b3`, or a large offset after an exported name. Don't draw conclusions from such lines.

## Work through it

1. `.ecxr` switches to the moment of the exception. Without it you see the error reporter's stack.
2. `k` shows the stack. Look for the topmost frame in your own code. A crash in `ntdll` or `ucrtbase` is nearly always caused by whoever called it with bad data.
3. `!analyze -v` gives a summary. Its "faulting module" is a guess.
4. `dv` and `dx variable` for locals in the selected frame (`.frame 3`). In release builds values may be optimised away or wrong.
5. `~*k` for all threads, if it's a hang or something was freed by another thread.
6. `u @rip` shows the instruction, and `r` the registers.

What the address in an access violation tells you:

- near 0, such as `0x18`: member at offset 0x18 of a null pointer
- `0xdddddddd`, `0xfeeefeee`: freed memory. `0xcdcdcdcd`: never initialised. `0xcccccccc`: uninitialised stack (all from debug builds)
- looks like text, such as `0x0065006c0062`: a buffer overrun wrote characters over a pointer
- execution at a strange address: a call through a freed object, or an unloaded DLL. `lm` lists unloaded modules at the end

**.NET:** in WinDbg, `!pe` prints the exception, `!clrstack` the managed stack, `!dumpheap -stat` the objects. `dotnet-dump analyze file.dmp` offers the same without WinDbg. For P/Invoke crashes suspect a wrong signature or a callback delegate that was collected: keep it in a static field.

## The crash is far from the cause

Heap corruption shows up at the next allocation. Make it crash at the moment of the bad write:

- Build with `/fsanitize=address` and repeat. Easiest, if you can rebuild.
- Page heap for an existing `.exe`: `gflags /p /enable app.exe /full` (admin, changes the registry). Turn it off with `gflags /p /disable app.exe`. The program gets slow and needs much memory.

## Report

Give the exception, the exact build, the stack from your code's first frame, the chain from cause to crash, and how sure you are. "Null pointer in `Doc::Save+0x42`, line 118, because `m_path` is empty after a cancelled dialog" can be checked. If the symbols didn't fit or the frame is a guess, say so. Then reproduce it with the state you read from the dump, since that's the only proof.
