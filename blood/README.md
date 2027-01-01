# Ghost's window in Blood

Ghost's whole window, written again in [Blood](https://blood-lang.org). It isn't finished, and Ghost still opens with today's window.

The engine runs beside it as `ghost-bridge.exe` (`crates/ghost-bridge`), which offers every function that today's window uses.

## What works

- Sessions, the full conversation, questions and permissions, the message box, menus and Ctrl+K
- Side pane: changes with comments and undo, committing and pushing, GitHub, browser, windows, terminals, background commands, gallery

## What is missing

- Settings, accounts, sign-in and plans. `more.blood` holds empty places for them.
- The dialogs for deleting, closing and updating
- The engine's `live_picture` call, for putting a picture of the page or a window into the message
- Tests for everything but `json.blood`

## Build

```powershell
cargo build -p ghost-bridge
node blood/fonts.mjs
cd blood; blood build -o ghost-ui.exe
```

The program looks for `fonts` and `ghost-bridge.exe` beside itself. `GHOST_UI` (the folder with `fonts`) and `GHOST_BRIDGE` (the path of the program) say otherwise.
