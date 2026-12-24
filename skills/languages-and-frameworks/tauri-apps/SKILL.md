---
name: tauri-apps
description: Build Tauri 2 desktop apps - commands, permissions, events, state, bundling, updater. Use for Tauri code, "not allowed" errors or moving from Tauri 1.
---

# Tauri 2 desktop apps

Checked against Tauri 2.13 (December 2026). Many examples online are for version 1, and those names don't exist any more.

## Version 1 names

| Version 1 | Version 2 |
|---|---|
| `@tauri-apps/api/tauri` | `@tauri-apps/api/core` |
| `appWindow` | `getCurrentWindow()` from `@tauri-apps/api/window` |
| `tauri::Window` | `tauri::WebviewWindow` |
| `app.get_window("main")` | `app.get_webview_window("main")`, with `use tauri::Manager` |
| `allowlist` in `tauri.conf.json` | Capability files in `src-tauri/capabilities/` |
| `fs`, `dialog`, `shell`, `http` in the API | Plugins: `npm run tauri add dialog` |
| `SystemTray` | `tauri::tray::TrayIconBuilder`, feature `tray-icon` |
| `app.emit_all` | `app.emit`, with `use tauri::Emitter` |
| `build.distDir`, `devPath` | `build.frontendDist`, `devUrl` |
| `shell.open` | the `opener` plugin |

`tauri add` does all three steps of adding a plugin: the npm package, the crate with `.plugin(...)`, and the permission. By hand one of them is easily missed.

## "not allowed" errors

`dialog.open not allowed. Permissions associated with this command: dialog:allow-open` names the solution. Add it to the capability of that window:

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "main",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "dialog:allow-open",
    { "identifier": "fs:allow-read-text-file", "allow": [{ "path": "$APPDATA/**" }] }
  ]
}
```

- `windows` must contain the label of the window. A second window with another label has no permissions at all.
- File access needs the command permission and a path scope. `**` doesn't match names starting with a dot.
- Files in `capabilities` are all active, unless `tauri.conf.json` lists some by name. Then only those are.
- Your own commands need no permission by default: every window can call every registered command. If a window shows content from the web, restrict them with `AppManifest::commands` in `build.rs`.

Prefer an own Rust command with a narrow purpose, such as `save_project`, to giving the page general file or shell access. Validate arguments there, because the page is the less trusted side.

## Commands

```rust
#[tauri::command]
async fn load(path: PathBuf, state: State<'_, AppState>) -> Result<Project, AppError> { ... }

tauri::Builder::default()
    .manage(AppState::default())
    .invoke_handler(tauri::generate_handler![load, save])
```

- A command without `async` runs on the main thread and freezes the window. Make everything that touches disk, network or takes over a few milliseconds `async`. Inside, blocking work goes to `tauri::async_runtime::spawn_blocking`.
- Arguments in JavaScript are camelCase: `invoke("load", { filePath })` for `file_path`.
- Async commands that take `State<'_, T>` or `&str` must return a `Result`.
- `generate_handler!` may be called only once. A second `invoke_handler` replaces the first.
- Errors must implement `Serialize`. For an enum from `thiserror`: `impl Serialize for AppError { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.serialize_str(&self.to_string()) } }`.
- `state.lock().unwrap()` held across an `.await` doesn't compile. Clone what you need and release it. A panic while holding it poisons the lock for good.
- Reading `State<Foo>` when `Arc<Foo>` was managed panics at run time. The types must match exactly.

Large data: returning a `Vec<u8>` turns it into a JSON array of numbers. Return `tauri::ipc::Response::new(bytes)` to get an `ArrayBuffer`. For progress or streams use `tauri::ipc::Channel<T>` as an argument, which is ordered and faster than events. For images and video from disk use `convertFileSrc` with the asset protocol and its scope.

Events are for "something happened" to several listeners. `listen` returns a promise of an unlisten function. Call it when the component is destroyed, or handlers add up.

## Windows and life cycle

- Create windows in `setup` or in async commands. Doing it in a sync command deadlocks on Windows.
- To avoid a white flash, set `"visible": false`, and show the window once the page has drawn.
- Close to tray: in `on_window_event` handle `WindowEvent::CloseRequested { api, .. }`, call `api.prevent_close()` and `window.hide()`.
- One instance only: `tauri-plugin-single-instance`, registered first. Size and position: `tauri-plugin-window-state`.
- Custom title bar: `"decorations": false` and `data-tauri-drag-region` on the element itself, as children don't inherit it. Needs `core:window:allow-start-dragging`.
- The page runs in WebView2 on Windows (Chromium, updates itself), WebKit on macOS and WebKitGTK on Linux. Check newer CSS on the oldest one you support.
- Paths: `app.path().app_data_dir()`. Bundled files: `app.path().resolve("x.json", BaseDirectory::Resource)`, declared under `bundle.resources`.

## Security settings

Set `app.security.csp`, for example `"default-src 'self'; img-src 'self' asset: http://asset.localhost; style-src 'self' 'unsafe-inline'"`. With `null` there is none, and injected HTML can call your commands. Don't load remote pages in a window with permissions.

## Building

- `npm run tauri build` creates NSIS `.exe` and WiX `.msi` installers under `src-tauri/target/release/bundle`. `--debug` keeps the developer tools, and `--no-bundle` is faster for a quick check.
- Works in dev, white window in the build: absolute asset paths, wrong `frontendDist`, or the CSP. Open the tools in a `--debug` build and read the console.
- The first line of `main.rs`, `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`, prevents a console window. Child processes still open one, unless started with `CREATE_NO_WINDOW` (0x08000000).
- Updater: create keys with `tauri signer generate`, set `bundle.createUpdaterArtifacts`, and keep the private key safe. Without it, existing installations can never be updated. This signature is separate from Windows code signing, and you want both.
- Set `[profile.release]` with `lto = true`, `codegen-units = 1`, `strip = true` for size. Development stays fast.

## Check

Test the installed build, not only `tauri dev`: capabilities, CSP, paths and the console window differ. Install it as a normal user in a folder with a space, start it twice, close it to the tray, and update it from the previous version. In code run `cargo clippy` in `src-tauri` and the type check of the front end, since `tauri dev` does neither.
