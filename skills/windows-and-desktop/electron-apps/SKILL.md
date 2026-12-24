---
name: electron-apps
description: Build secure Electron apps - preload bridge, IPC, sandbox, windows, packaging, updates. Use for Electron code, a blank packaged window or old nodeIntegration style.
---

# Electron apps

Checked against Electron 45 and electron-builder 26 (December 2026). Only the newest three major versions get security fixes, with a new one every eight weeks. Look at `package.json`, and suggest an upgrade if it's older.

## Three parts

| Part | May | May not |
|---|---|---|
| Main process | Files, windows, system | Long calculations: they freeze all windows |
| Preload | Offer a few functions to the page | Contain logic |
| Page (renderer) | Interface | Node, files, `require` |

If an example uses `nodeIntegration: true`, `contextIsolation: false`, `remote` or `require("electron")` in the page, it's old. Don't copy it. With these, any injected HTML runs code on the user's computer.

```ts
// main.ts
const win = new BrowserWindow({
  width: 1100, height: 720, show: false, backgroundColor: "#16181b",
  webPreferences: { preload: path.join(import.meta.dirname, "preload.cjs") },
});
win.once("ready-to-show", () => win.show());
```

`contextIsolation: true`, `sandbox: true` and `nodeIntegration: false` are the defaults. Leave them.

```ts
// preload.ts, bundled to one CommonJS file
import { contextBridge, ipcRenderer } from "electron";
contextBridge.exposeInMainWorld("app", {
  openDocument: () => ipcRenderer.invoke("doc:open"),
  saveDocument: (id: string, text: string) => ipcRenderer.invoke("doc:save", id, text),
  onProgress: (fn: (n: number) => void) => {
    const h = (_: unknown, n: number) => fn(n);
    ipcRenderer.on("progress", h);
    return () => ipcRenderer.off("progress", h);
  },
});
```

- Never expose `ipcRenderer` itself or a general `send(channel, ...)`. One function per purpose.
- A sandboxed preload can't load other files or npm packages, so bundle it. It has to be CommonJS. An ESM preload works only with `sandbox: false`.
- "window.app is undefined": wrong path, or an error in the preload. It appears in the page's console.

```ts
ipcMain.handle("doc:save", async (e, id: unknown, text: unknown) => {
  if (!isOurPage(e.senderFrame)) throw new Error("refused");
  if (typeof id !== "string" || typeof text !== "string") throw new Error("bad arguments");
  await saveDocument(pathForId(id), text);
});
```

Check sender and arguments as with a public server. Take ids, not paths, from the page. Don't use `sendSync`, which blocks the interface. Errors arrive in the page as text only, so return `{ ok: false, code }` for expected ones. Large data as `ArrayBuffer`, or through a `MessagePort`.

## Closing the usual holes

- Load your own files through your own scheme (`protocol.handle("app", ...)`), not `file://`. Check that the resolved path stays in the folder. Register the scheme before `ready` with `standard: true, secure: true`.
- Policy in the HTML or header: `default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'`.
- Navigation and new windows:

```ts
app.on("web-contents-created", (_e, wc) => {
  wc.on("will-navigate", (ev, url) => { if (!url.startsWith("app://main/")) ev.preventDefault(); });
  wc.setWindowOpenHandler(({ url }) => {
    if (URL.canParse(url) && new URL(url).protocol === "https:") void shell.openExternal(url);
    return { action: "deny" };
  });
});
session.defaultSession.setPermissionRequestHandler((_wc, _p, done) => done(false));
```

`shell.openExternal` with an unchecked address can start programs. Foreign pages go into a `WebContentsView` without preload, never into your main window. `<webview>` and `BrowserView` are obsolete.

- Secrets: `safeStorage`, in current versions with `encryptStringAsync` and `decryptStringAsync`. No keys in the package, since anyone can unpack `app.asar`.
- Fuses: turn off `RunAsNode` and `EnableNodeCliInspectArguments`, and turn on `OnlyLoadAppFromAsar` and `EnableEmbeddedAsarIntegrityValidation`, through `electronFuses` in electron-builder.

## Feeling right on Windows

- `app.requestSingleInstanceLock()`, and on `second-instance` bring the window forward and take over file names from `argv`.
- `app.setAppUserModelId("com.example.myapp")`, the same as `appId`. Without it notifications and taskbar grouping don't work.
- Save size and position, and check that the monitor still exists (`screen.getDisplayMatching`).
- `titleBarStyle: "hidden"` with `titleBarOverlay: { color, symbolColor, height }` keeps the real buttons and the snap menu.
- Heavy work into `utilityProcess.fork()`, not into the main process.
- Paths: `app.getPath("userData")`. It must be the same in development and later, or data seems to have vanished, so set the name early.

## Packing

```yaml
# electron-builder.yml
appId: com.example.myapp
productName: MyApp
files: ["dist/**", "package.json"]
asarUnpack: ["**/*.node"]
win: { target: nsis, icon: build/icon.ico }
nsis: { oneClick: false, perMachine: false, allowToChangeInstallationDirectory: true }
publish: { provider: github }
```

**White window after packing.** Start `dist\win-unpacked\MyApp.exe` from a terminal with `--enable-logging`, and open the developer tools once. Causes, by frequency:

1. Paths beginning with `/assets/...`: set `base: "./"` in Vite, or use your own scheme.
2. The page still loads `http://localhost:5173`. Decide with `app.isPackaged`.
3. Files missing in `files`. Look with `npx asar list dist\win-unpacked\resources\app.asar`.
4. A package needed while running is in `devDependencies`.
5. The policy blocks something.

**Native modules** (`better-sqlite3`, `sharp`) must be built for Electron's version, not for Node's: `npx electron-builder install-app-deps`. "was compiled against a different Node.js version" means exactly this. Prefer modules with N-API, which don't have the problem.

Since 45 the `electron` package no longer downloads its program during `npm install`, but at the first use. In CI and offline builds plan for this step.

**Size:** 80 to 100 MB as an installer is normal. Bundle your code, and put only native modules into `dependencies`. Remove languages with `electronLanguages`.

## Updates

`electron-updater` with NSIS: `autoUpdater.checkForUpdatesAndNotify()`, some time after the start. It needs `latest.yml` beside the installer, and checks the publisher if the program is signed. Without a signature you have neither that check nor trust in Windows. Don't restart unasked. Install when quitting. Test from the previous version, since an updater that doesn't work can't repair itself.

## Check

- In the page's console: `typeof require`, `typeof process` and `typeof module` are `"undefined"`.
- `npx @electron/fuses read --app dist\win-unpacked\MyApp.exe`.
- Test the installed program: start twice, open a file by double click, offline, 150% scale, standby.
- Kill the page process (`app.getAppMetrics` shows its number): `render-process-gone` is handled and the window reloads.
- Memory after an hour of use. Each window needs 50 to 150 MB.
