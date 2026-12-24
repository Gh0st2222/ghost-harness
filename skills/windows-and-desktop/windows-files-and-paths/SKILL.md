---
name: windows-files-and-paths
description: Handle Windows paths, locked files, long paths, safe saving, file watching and app folders. Use for "file in use", access denied, corrupt saves or where to store data.
---

# Files and paths on Windows

## A file is in use

Find the holder before changing code. Run `scripts/who-locks.ps1`, which asks the Windows Restart Manager and needs no admin rights for your own processes:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/who-locks.ps1 "C:\path\file.dll"
```

It reports files only. For a folder that can't be deleted, the usual cause is a shell or program whose current directory is inside it.

What the holder tells you:

- **Your own program:** a handle isn't closed. Look for a stream without `using`, `with` or `defer`, and for a child process that inherited the handle.
- **Nothing found, and it works a moment later:** antivirus, the search indexer or OneDrive opened the file just after you wrote it. Retry 5 times, waiting 50, 100, 200, 400 and 800 ms. Retry only on sharing violation (32), lock violation (33) and access denied (5), and let every other error through at once.
- **An old copy of the app:** a running `.exe` or loaded `.dll` can't be overwritten or deleted, but it can be renamed. Updaters use this: rename the old one, write the new one, delete the old one at next start.

Opening a file to read denies others write access or deletion unless you allow it. To read a log that another program is writing, open with full sharing: `new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete)`. `File.ReadAllText` fails here, because it allows only reading. Python's `open()` shares reading and writing, but not deletion.

## Save without losing data

Writing straight over a settings or document file leaves it empty or cut off after a crash or power loss. Write next to it, flush, then swap:

```python
def save(path: Path, data: bytes) -> None:
    tmp = path.with_name(f"{path.name}.{os.getpid()}.tmp")
    try:
        with open(tmp, "wb") as f:
            f.write(data)
            f.flush()
            os.fsync(f.fileno())
        os.replace(tmp, path)   # add the retry above around this line
    finally:
        tmp.unlink(missing_ok=True)
```

- The temporary file must be in the same folder. From `%TEMP%` it may be on another drive, and then the move is a copy that can stop halfway.
- `os.rename`, and `File.Move` without `overwrite: true`, fail on Windows when the target exists. Use `os.replace`, `File.Move(tmp, path, true)`, `fs.renameSync` or `std::fs::rename`.
- The new file takes on default permissions and loses alternate streams. When those must survive, use `File.Replace` or the Win32 call `ReplaceFileW`.
- Two instances can still overwrite each other's changes. If the program can run twice, hold a named mutex while reading, changing and saving.

## Where files belong

| Content | Folder |
|---|---|
| Settings that should follow the user | `%APPDATA%\Company\App` |
| Caches, logs, local databases, large data | `%LOCALAPPDATA%\Company\App` |
| Documents the user made | Ask with a save dialog, starting in Documents |
| Data shared by all users | `%PROGRAMDATA%\Company\App`, with permissions set by the installer |
| Never | The program's own folder, `C:\`, or the current directory |

Ask Windows for these folders: `Environment.GetFolderPath`, `SHGetKnownFolderPath`, `app.getPath`, the `dirs` crate. Don't build `C:\Users\<name>\Documents`, because OneDrive moves Documents and Desktop for many people. The current directory is often `C:\Windows\System32` when started at logon or by the scheduler, so resolve bundled files from the location of the executable.

Programs installed as MSIX get a private copy of writes to `AppData`. Files that "disappear" for other programs are under `%LOCALAPPDATA%\Packages\<package>\LocalCache`.

## Names and lengths

- Not allowed in names: `< > : " / \ | ? *` and characters below 32. A trailing dot or space is silently dropped, so `report.` and `report` are the same file. Avoid `CON`, `PRN`, `AUX`, `NUL`, `COM1` to `COM9` and `LPT1` to `LPT9`, with or without an extension. A colon doesn't always fail: writing `notes:old.txt` creates an empty-looking file `notes` with the text in a hidden stream.
- Names compare without regard to case but keep their spelling. Compare with `OrdinalIgnoreCase`, not by lowercasing. A rename that changes only the case needs two steps in many tools, including git (`git mv Foo tmp`, then `git mv tmp foo`).
- The limit is 260 characters for the whole path. Longer paths need the registry value `LongPathsEnabled` = 1 and also a `longPathAware` manifest in the program itself, so setting one alone changes nothing. .NET, Python and PowerShell 7 are prepared. Windows PowerShell 5.1, Explorer and many older tools aren't. The prefix `\\?\C:\...` works without either, but only for absolute paths with backslashes.
- `C:file.txt` without a slash is relative to the current directory of drive C. In .NET `Path.Combine(base, name)`, and in Python `base / name`, throw `base` away when `name` starts with a slash or a drive. For names from outside, resolve the full path and check that it still starts with the base folder plus a separator.
- In PowerShell use `-LiteralPath` for real paths. `-Path` treats `[` and `]` as wildcards, so `file[1].txt` isn't found.

## Watching for changes

Every file watcher here (`FileSystemWatcher`, `fs.watch`, `notify`) sits on the same call with the same weaknesses:

- One save causes several events, and editors save by replacing, so you see delete, create and rename for a "change". Collect events for 100 to 200 ms, then look at the disk once.
- Watch the folder, not the file. After a replacing save, a watch on the file itself points at nothing.
- The buffer overflows in a burst, such as a git checkout. Handle the overflow or error event by scanning everything again.
- The file may still be being written. Open it with the retry above.
- Network shares and WSL paths drop events or send none. Poll there, every few seconds.

## Check

Test saving with a folder whose name has a space, a bracket and a non-ASCII letter, such as `C:\Temp\Zoë [1] test`. Hold the target open in a second process during a save and see that the old content survives and the error names the file. Kill the program in the middle of a loop of saves and confirm that the file always parses.
