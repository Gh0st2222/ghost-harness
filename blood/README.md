# Ghost's window in Blood

Ghost's whole window, written again in [Blood](https://blood-lang.org). Ghost opens with it. The earlier one, in `app/ui`, is still in the same installer.

`ghost-app.exe` starts `ghost-ui.exe` and ends. If no window comes up within 15 seconds, it shows the earlier one itself (`app/src-tauri/src/blood.rs`). The engine runs beside the window as `ghost-bridge.exe` (`crates/ghost-bridge`), with the same functions the earlier window calls. They talk in lines of JSON, and pixels follow as bytes.

## Where things are

| File | What it holds |
|---|---|
| `main.blood` | the window, its keys, and the loop that listens to the engine |
| `state.blood`, `live.blood` | everything that is known, and what the engine reports |
| `act.blood`, `deeds.blood` | what a click or a key does, by name: `State.act("stage:changes")` |
| `chat.blood`, `steps.blood` | the conversation and each step in it |
| `box.blood`, `menus.blood`, `frame.blood` | the message box, menus, the session list |
| `panes.blood` | changes, GitHub, browser, windows, terminals, background commands, gallery |
| `crew.blood`, `teams.blood` | teams: what the engine says about one and where each card stands, then everything drawn of it |
| `writing.blood`, `script.blood` | places to write in, with emoji and text from right to left |
| `drop.blood`, `win/drop.c` | files dropped on the window |
| `settings.blood`, `account.blood` | settings and dialogs, services, sign-in and plans |
| `text.blood`, `page.blood`, `look.blood` | measuring and laying out text, drawing it, colours and icons |

Names of actions are shared by all files. A new one has to be new everywhere.

## What Ghost does by itself

Blood's own library for windows doesn't take dropped files, draws emoji in one colour, doesn't lay out text from right to left, and has no see-through windows. Ghost adds these four:

- `win/drop.c` takes the dropped files from Windows.
- Emoji are small pictures, which the engine draws with the fonts of Windows. Only the window has them. A model gets the characters, as before.
- `script.blood` puts text from right to left in order. Fields of one line, such as a search, still use the library.
- For Glass, Windows blurs what is behind the window.

`win/drop.c` is the only part in C. A change to it needs `blood check` too, because `package.blood` lists its functions.

## Build

`build.ps1` in the main folder does all of it for a release. To try a change:

```powershell
cargo build -p ghost-bridge
node blood/fonts.mjs
cd blood; blood build -o ghost-ui.exe
blood test text_tests.blood
```

The program looks for `fonts` and `ghost-bridge.exe` beside itself. `GHOST_UI` (the folder with `fonts`) and `GHOST_BRIDGE` (the path of the program) say otherwise. A plain build only runs on processors like yours, so a release sets `BLOOD_CPU=generic`. `ghost-setup.exe --dress ghost-ui.exe ghost-app.exe` gives it Ghost's icon and takes the console away.
