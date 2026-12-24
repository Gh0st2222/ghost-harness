---
name: python-to-exe
description: Turn a Python program into a Windows executable with PyInstaller or Nuitka - data files, hidden imports, size, antivirus alarms. Use when a script must run without Python.
---

# Python program to Windows executable

Checked against PyInstaller 6.22 and Nuitka 4.4 (December 2026).

## Is an .exe the right thing?

- For colleagues with some technical knowledge `uv tool install <package>` or `uvx <package>` is simpler, updates easily and triggers no virus alarm.
- For everyone else: PyInstaller by default. It packs Python and your files together, and doesn't make anything faster.
- Nuitka translates to C. Better start-up and fewer false alarms, but builds take many minutes and need a compiler. Take it if PyInstaller's result isn't good enough.

An `.exe` runs on the system it was built on or newer, for the same processor type. Build on Windows for Windows. Neither hides your source code or any key in it.

## Build

In a clean environment that holds only what the program needs. Otherwise half of your global installation ends up inside.

```powershell
uv venv .build --python 3.13
uv pip install --python .build -r requirements.txt pyinstaller
.build\Scripts\pyinstaller --noconfirm --clean --onedir --name MyApp --icon app.ico --windowed src\main.py
.\dist\MyApp\MyApp.exe
```

**`--onedir` instead of `--onefile`,** unless one single file is demanded. One file unpacks itself into a temporary folder at every start, which takes seconds, attracts virus scanners and leaves remains after a crash. Pack the folder with an installer.

`--windowed` for programs with an interface. Leave it out while testing, or you won't see errors.

PyInstaller writes `MyApp.spec`. From then on edit that file, commit it and build with `pyinstaller MyApp.spec`. Options on the command line are then ignored.

## "Works in Python, not as .exe"

Start it from a terminal, without `--windowed`, and read the message.

**`ModuleNotFoundError`:** PyInstaller sees only visible imports, not those by name (`importlib`, plugins, drivers). `--hidden-import package.module`, or for a whole package `--collect-submodules package`. Look at `build\MyApp\warn-MyApp.txt`. Most entries there are harmless.

**`FileNotFoundError` for own files:** include them and find them:

```python
from pathlib import Path
BASE = Path(__file__).resolve().parent
template = (BASE / "data" / "template.html").read_text(encoding="utf-8")
```

with `--add-data "src/data;data"` (source, separator, target folder). `__file__` points to the right place in the finished program too. For files in packages use `importlib.resources.files("mypkg")`, and `--collect-data mypkg`. For packages that ask for their own version `--copy-metadata name`.

**Writing beside the program** fails in `Program Files`, and with one file it lands in the temporary folder that disappears. User data goes to `%LOCALAPPDATA%\MyApp` (`platformdirs`). The folder of the `.exe` itself is `Path(sys.executable).parent`.

**Many windows open, endlessly:** `multiprocessing` starts the `.exe` again. First line in the main block:

```python
if __name__ == "__main__":
    import multiprocessing
    multiprocessing.freeze_support()
    main()
```

**`sys.stdout` is `None`** with `--windowed`. Any `print` or progress bar then fails with `'NoneType' object has no attribute 'write'`. Log to a file, and at the start:

```python
if sys.stdout is None:
    sys.stdout = sys.stderr = open(os.devnull, "w", encoding="utf-8")
```

**Calls with `sys.executable`** start your program, not Python. `subprocess.run([sys.executable, "-m", ...])` doesn't work.

**Child programs find wrong DLLs,** since PyInstaller changes the search path. Black windows with child processes: `creationflags=subprocess.CREATE_NO_WINDOW`.

**A DLL is missing:** `--collect-binaries package`, or `--add-binary`. On a PC without developer tools often the Visual C++ runtime.

## Show errors

A windowed program that fails at the start simply vanishes. Put this at the top, before the large imports:

```python
import sys, traceback, ctypes, os
from pathlib import Path

def crash(kind, value, tb):
    log = Path(os.environ["LOCALAPPDATA"]) / "MyApp" / "crash.log"
    log.parent.mkdir(parents=True, exist_ok=True)
    log.write_text("".join(traceback.format_exception(kind, value, tb)), encoding="utf-8")
    ctypes.windll.user32.MessageBoxW(None, f"MyApp has to close.\n\nDetails: {log}", "MyApp", 0x10)

sys.excepthook = crash
```

## Size

A small program has 10 to 15 MB, with Qt 60 to 120, with pandas and NumPy about 100. To reduce it: clean environment, `--exclude-module tkinter` (and `matplotlib`, `scipy`, `IPython`, which come along unnoticed), only the Qt modules you use (`PySide6-Essentials`). Look at what's large in `dist\MyApp\_internal`. Don't use UPX. It saves little, triggers alarms and can damage DLLs.

## Virus alarms

PyInstaller's starter program is also used by malware, so scanners know it. What helps, in this order: `--onedir`, the newest PyInstaller version, version information (`--version-file`) and an icon, a signature with a real certificate, an installer, and reporting the false alarm to the manufacturer. Compiling the starter yourself or using Nuitka changes the pattern. Don't tell users to switch off their protection.

## Nuitka

```powershell
.build\Scripts\python -m nuitka --mode=standalone --windows-console-mode=disable --enable-plugin=pyside6 --windows-icon-from-ico=app.ico --include-data-dir=src/data=data --output-dir=out src\main.py
```

It needs Visual Studio's C++ tools, or offers to download a compiler. Ask before allowing that. `--mode=standalone` and `--mode=onefile` replace the older single switches.

## Check

- Copy `dist\MyApp` to a PC or a virtual machine **without Python** (Windows Sandbox is enough), and test every function, not only the start. Hidden imports show only when a function is used.
- Without such a machine: take Python out of the path (`$env:PATH = "$env:SystemRoot\System32"`), start it from another folder, and say that no clean PC was available.
- A path with a space and an umlaut, a normal user without admin rights, two starts at once.
- Time from double click to window. Over 3 seconds: check for one-file mode and slow imports.
- Report size, Python version, command and what you couldn't test.
