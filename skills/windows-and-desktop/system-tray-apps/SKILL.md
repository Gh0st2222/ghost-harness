---
name: system-tray-apps
description: Build an app that lives in the Windows notification area - menu, single instance, autostart, notifications, hotkeys. Use for tray icons and small background utilities with a UI.
---

# Apps in the notification area

## What people expect

- Left click opens the main thing, right click the menu. Both work with the keyboard (Win+B, arrows, Enter, menu key).
- The menu is short. Most important first, state visible (ticks, "Paused until 14:00"), then Settings, and Quit at the very end. Quit really ends it.
- The icon shows the state by shape, not only by colour.
- Closing the window hides it. Tell the user the first time, once.
- Windows 11 puts new icons into the hidden area, and programs can't change that. If the icon matters, explain in the first run how to drag it out. Never rely on it being seen.
- Without a click nothing opens. No window in front while someone types.

If a scheduled task or a normal window does the job, don't build a tray app.

## Which toolkit

Take what the project has: `NotifyIcon` in WinForms (also from WPF), `Tray` in Electron, `TrayIconBuilder` in Tauri, the `tray-icon` crate in Rust, `pystray` in Python, `Shell_NotifyIconW` in C++. In .NET without a window: `Application.Run(new ApplicationContext())`.

## Win32 rules that apply to all

```cpp
NOTIFYICONDATAW nid{ sizeof nid };
nid.hWnd = hwnd;
nid.uID = 1;
nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
nid.uCallbackMessage = WM_APP + 1;
nid.hIcon = icon;
wcscpy_s(nid.szTip, L"MyApp, last sync 14:02");
Shell_NotifyIconW(NIM_ADD, &nid);
nid.uVersion = NOTIFYICON_VERSION_4;
Shell_NotifyIconW(NIM_SETVERSION, &nid);
```

With version 4 the event is in `LOWORD(lParam)` and the position in `wParam`. React to `NIN_SELECT`, `NIN_KEYSELECT` and `WM_CONTEXTMENU`.

1. **Explorer restarts,** and all icons vanish. Register `RegisterWindowMessageW(L"TaskbarCreated")`, and add the icon again when it arrives. This message goes only to top-level windows, not to message-only windows (`HWND_MESSAGE`). Use a hidden normal window.
2. **The menu doesn't close** when clicking elsewhere: call `SetForegroundWindow(hwnd)` before `TrackPopupMenuEx`, and `PostMessage(hwnd, WM_NULL, 0, 0)` afterwards.
3. **Dead icons** remain until the mouse passes over them, if the program ended without `NIM_DELETE`. Remove it on every ordinary way out.
4. `NIM_ADD` may fail right after signing in, when the taskbar isn't ready. Try again for some seconds.
5. Icon: an `.ico` with 16, 20, 24, 32, 40 and 48 pixels, loaded with `LoadIconMetric(..., LIM_SMALL, ...)`. Supply a light and a dark one. The taskbar's colour is in the value `SystemUsesLightTheme`, which isn't the one for apps.
6. The tooltip holds 127 characters.

In Python and Electron keep the tray object in a global variable. If it's collected as garbage, the icon disappears after some minutes.

## One instance only

Create a named mutex. If it exists, wake the first instance and end:

```cpp
HANDLE m = CreateMutexW(nullptr, FALSE, L"Local\\Example.MyApp");
if (GetLastError() == ERROR_ALREADY_EXISTS) {
  if (HWND w = FindWindowW(L"Example.MyApp.Hidden", nullptr)) {
    DWORD pid; GetWindowThreadProcessId(w, &pid);
    AllowSetForegroundWindow(pid);              // or the first one may only blink in the taskbar
    PostMessageW(w, WM_APP + 2, 0, 0);
  }
  return 0;
}
```

`Local\` counts per signed-in user, `Global\` for the whole machine. To pass on arguments, use `WM_COPYDATA` or a named pipe. Electron has `requestSingleInstanceLock()`, Tauri a plugin.

## Autostart

- Per user, without admin rights: value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, with the path in quotes and an argument: `"C:\...\MyApp.exe" --background`.
- **Off by default,** or asked for in the first run, with a switch in the settings.
- Show the real state. Users can also switch it off in Task Manager, which is stored under `Explorer\StartupApproved\Run`. An odd first byte there means disabled. Don't override that decision.
- Remove the entry when uninstalling. Write the path anew after an update if it changed.
- Packaged apps (MSIX) use `StartupTask`.
- After signing in the machine is busy: show the icon at once, and begin network and disk work after 10 to 30 seconds.

If it has to run with admin rights, a scheduled task with "highest privileges" at sign-in avoids the prompt. Think first about whether only a small part needs the rights.

## Notifications

Only for something the user would want to know now, and can act on. Say what happened, not who you are: "Backup failed: drive E: is full", with the button "Choose another drive".

For toasts Windows must know the program: an unpackaged program needs a start menu shortcut with an `AppUserModelID` and the same ID set in the process, which the libraries do (`Microsoft.Windows.AppNotifications` in the Windows App SDK, the notification plugins of Tauri and Electron with `app.setAppUserModelId`). If nothing appears, check this ID, focus mode and Settings, System, Notifications, in that order. Programs running as admin can have problems with clicks. Replace an old notification of the same kind instead of stacking.

## Global shortcuts

`RegisterHotKey(hwnd, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'K')`. It fails if someone else has it: say so, and let the user choose another. No Win combinations (reserved) and no Ctrl+Alt on their own letters, as AltGr is the same on many keyboards and types characters there. Avoid keyboard hooks. They slow down typing, and virus scanners take them for spies.

## Being a good guest

The program runs all day, so an idle one needs 0% CPU. No timers under a second, and wait for events instead of asking (`ReadDirectoryChangesW`, `WM_POWERBROADCAST`, `WM_SETTINGCHANGE`). Stop drawing when hidden. After standby, connections are dead: reconnect on `PBT_APMRESUMEAUTOMATIC`. At `WM_QUERYENDSESSION` save quickly, and answer `TRUE`. Electron needs over 100 MB for a tray icon. Mention that to the user when you choose.

## Check

- Restart Explorer (ask first, since it closes the user's folder windows), or send the `TaskbarCreated` message to your own window: the icon comes back.
- Start it twice: the first window comes to the front.
- 100%, 150% and 200% scale, light and dark taskbar: sharp and visible.
- Keyboard only. Standby and back. Sign out and in with autostart on and off.
- Ten minutes idle: CPU time in Task Manager barely moves, handles stay level.
- Quit: no process and no icon remain.
