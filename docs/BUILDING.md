# Building and testing

Needs Rust 1.95 or newer, Node and the Visual Studio C++ build tools.

```powershell
.\build.ps1
```

| Check | Command |
|---|---|
| Unit tests | `cargo test` |
| Whole agent, with a scripted model | `sh tests/agent.sh <scratch folder>` |
| The real window | `node tests/app.mjs target/debug/ghost-app.exe <scratch folder> "<full path>/tests/app-tour.mjs"` |
| False alarms of the error check, over any folder of working code | `cargo run --release -p ghost-core --example scan <folder>` |
| Background control, with focus and pointer measured | `sh tests/screen.sh <scratch folder>` |

Give each check its own empty scratch folder. The checks clear it before a new run. The pictures in the README come from `docs/pictures/source`, where `shoot.mjs` says how to take them again.

[The plan](PLAN.md) explains why Ghost is built the way it is.
