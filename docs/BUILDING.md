# Building and testing

Needs Rust 1.95 or newer, Node and the Visual Studio C++ build tools.

```powershell
.\build.ps1
```

The installer is Ghost's own program, in `crates/ghost-setup`. It lands in `target\release\installer`. Without a window: `/S` installs, `/D=C:\folder` chooses the folder, `--no-desktop` leaves out the shortcut. The uninstaller takes `--quiet`, and `--data` to remove sessions, settings and keys as well.

A release needs a tag such as `v0.2.0` and the installer under its original name. Ghost finds it by that name and compares the checksum GitHub makes.

| Check | Command |
|---|---|
| Unit tests | `cargo test` |
| Marks inside changed lines | `node tests/words.mjs` |
| The installer's own window, in a folder and registry key of its own | `pwsh tests/setup.ps1 <installer> <scratch folder>` |
| An update from start to finish, with a stand-in for GitHub | `node tests/update.mjs <installer> <scratch folder>` |
| Notifications, asked of Windows itself without a banner | `cargo test -p ghost-app -- --ignored windows_takes_it` |
| Whole agent, with a scripted model | `sh tests/agent.sh <scratch folder>` |
| The real window | `node tests/app.mjs target/debug/ghost-app.exe <scratch folder> "<full path>/tests/app-tour.mjs"` |
| False alarms of the error check, over any folder of working code | `cargo run --release -p ghost-core --example scan <folder>` |
| Background control, with focus and pointer measured | `sh tests/screen.sh <scratch folder>`, and again with `HIDDEN=1` for the hidden screen |

A few window tests need a setting, which their first lines name: `NO_KEY=1`, `GHOST_GRACE=2`, `GHOST_PATIENCE`, `GHOST_NAP` or `GHOST_TARGET`.

Give each check its own empty scratch folder. The checks clear it before a new run. The pictures in the README come from `docs/pictures/source`, where `film.mjs` and `titles.mjs` say how to take them again.

[The plan](PLAN.md) explains why Ghost is built the way it is.
