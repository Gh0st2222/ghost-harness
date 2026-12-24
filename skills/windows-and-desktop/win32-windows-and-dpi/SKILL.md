---
name: win32-windows-and-dpi
description: Build or fix native Win32 windows - DPI scaling, custom title bars, dark mode, painting, message loops. Use for C++, Rust or C# code that calls the Windows API for UI.
---

# Native Win32 windows

Examples are in C++. The names are the same in the `windows` crate and through CsWin32 in C#.

## Scaling

Declare it in the manifest, not in code, so that it holds from the first moment:

```xml
<dependency><dependentAssembly>
  <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
    processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
</dependentAssembly></dependency>
<application xmlns="urn:schemas-microsoft-com:asm.v3">
  <windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
  </windowsSettings>
</application>
```

Without the first part buttons look like Windows 2000, and a program that uses `TaskDialog` or `LoadIconMetric` doesn't start at all (exit code `0xC0000138`). Embed it with the linker options `/MANIFEST:EMBED /MANIFESTINPUT:app.manifest`. Blurry text means it isn't embedded: extract it with `mt.exe -inputresource:app.exe;#1 -out:x.xml`.

- Write all sizes for 96 dpi, and convert when using them: `MulDiv(12, GetDpiForWindow(hwnd), 96)`.
- `WM_DPICHANGED`: take the rectangle from `lParam` with `SetWindowPos`, and recreate fonts, icons and bitmaps for `HIWORD(wParam)`.
- `GetSystemMetricsForDpi`, `AdjustWindowRectExForDpi` and `SystemParametersInfoForDpi` instead of the forms without `ForDpi`.
- Font: `SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, ...)`, which gives `lfMessageFont`. Not `DEFAULT_GUI_FONT`.
- Load icons with `LoadIconWithScaleDown` at the size needed.
- Create the window hidden, read its DPI, set the size, then show it. `CW_USEDEFAULT` picks the monitor, whose scale you can't know beforehand.

## Message loop

```cpp
MSG msg;
while (GetMessageW(&msg, nullptr, 0, 0) > 0) {        // -1 is an error
  if (IsDialogMessageW(hwnd, &msg)) continue;         // Tab, Enter, Esc between controls
  TranslateMessage(&msg);
  DispatchMessageW(&msg);
}
```

- Nothing slow here. After 5 seconds Windows shows "Not responding". Workers report with `PostMessageW(hwnd, WM_APP + 1, ...)`. Never call `SendMessage` from a thread the window waits for.
- Everything you don't handle goes to `DefWindowProcW`. Return 0 only for messages you've dealt with.
- Store the object pointer in `GWLP_USERDATA` at `WM_NCCREATE`, from `CREATESTRUCT::lpCreateParams`. Some messages come before, so check for null. Delete it at `WM_NCDESTROY`, the last one.
- `WM_CLOSE` asks (unsaved changes?), then `DestroyWindow`. `WM_DESTROY` calls `PostQuitMessage(0)`, only for the main window.
- Coordinates: `GET_X_LPARAM(lParam)`, not `LOWORD`, since monitors to the left have negative values.
- No exception may leave the window procedure. In Rust no panic.

## Painting without flicker

- Return 1 for `WM_ERASEBKGND`, and paint the complete area in `WM_PAINT`.
- Paint into memory, then copy: `BeginBufferedPaint(hdc, &rc, BPBF_COMPATIBLEBITMAP, nullptr, &mem)` and `EndBufferedPaint`, after `BufferedPaintInit` once per thread.
- `WM_PAINT` needs `BeginPaint` and `EndPaint`. Without them it's sent again and again, and one core is fully busy.
- `WS_CLIPCHILDREN` on the parent.
- Change something: `InvalidateRect(hwnd, &part, FALSE)`. Don't paint from outside.
- Restore the old object in a DC and delete what you created. `GDI objects` in Task Manager must not grow. The limit is 10,000.
- For much text, smooth shapes or animation use Direct2D and DirectWrite with a flip-model swap chain, not GDI. Recreate everything on `D2DERR_RECREATE_TARGET`.

## Dark mode

Only the title bar is officially supported:

```cpp
BOOL dark = TRUE;
DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE /* 20 */, &dark, sizeof dark);
```

Read the setting from `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`, value `AppsUseLightTheme`, and look again at `WM_SETTINGCHANGE` with the text `ImmersiveColorSet`. Common controls have no public dark mode. `SetWindowTheme(h, L"DarkMode_Explorer", nullptr)` makes scroll bars dark, and works by observation, not by promise. The rest you draw yourself through `WM_CTLCOLOR*` and custom draw, or you use WinUI 3, WebView2 or an own renderer. Tell the user this early. When high contrast is on (`SPI_GETHIGHCONTRAST`), use the system colours.

Windows 11: rounded corners with `DWMWA_WINDOW_CORNER_PREFERENCE` (33), Mica with `DWMWA_SYSTEMBACKDROP_TYPE` (38, from 22H2). On Windows 10 these calls return an error. Ignore it.

## Custom title bar

Keep the real frame, so that shadow, snapping and animation remain, and only extend your area into it. Don't use `WS_POPUP`.

1. `WM_NCCALCSIZE` with `wParam` true: let `DefWindowProcW` calculate, then put `top` back to its original value. When maximised add the frame's thickness (`SM_CYSIZEFRAME` plus `SM_CXPADDEDBORDER`, for the DPI), or the upper edge is cut off. Leave one pixel free if the taskbar hides itself.
2. Call `SetWindowPos` with `SWP_FRAMECHANGED` once after creating.
3. `WM_NCHITTEST`: first ask `DefWindowProcW`. If it says `HTCLIENT`, return `HTTOP` for the upper resize strip, `HTCAPTION` for the empty bar, and `HTMINBUTTON`, `HTMAXBUTTON` and `HTCLOSE` for your buttons.
4. `HTMAXBUTTON` makes the snap menu of Windows 11 appear. The mouse messages for it then arrive as `WM_NCMOUSEMOVE`, `WM_NCLBUTTONDOWN` and `WM_NCLBUTTONUP`. Handle these for hover and click.
5. Right click on the bar opens the system menu: `GetSystemMenu` plus `TrackPopupMenu`.

Then test double click, dragging from the maximised state, Win+arrow, Alt+Space, touch, and a second monitor with another scale.

## Further traps

- Use the `W` functions and `L""` texts. `L"..."` sizes count characters, not bytes: `ARRAYSIZE(buf)`, not `sizeof(buf)`.
- After a failure call `GetLastError()` immediately. `CreateWindowExW` returning null with error 0 mostly means that your window procedure returned 0 for `WM_NCCREATE` instead of `TRUE`.
- `WPARAM` and `LPARAM` have 64 bits. Use `SetWindowLongPtrW`.
- Start-up: `STARTUPINFO` may ask for a minimised window, so pass `nCmdShow` on to `ShowWindow`.
- Save the position with `GetWindowPlacement`, and check with `MonitorFromRect(..., MONITOR_DEFAULTTONULL)` whether that monitor still exists.
- Keyboard: `WM_CHAR` for text, `WM_KEYDOWN` for keys. Alt combinations arrive as `WM_SYSKEYDOWN`. Pass them on, or Alt+F4 stops working.
- Screen readers see standard controls. For something drawn by yourself you need UI Automation through `WM_GETOBJECT`.

## Check

Start at 100%, 150% and 200%, and drag the window between monitors with different scales. Resize it quickly and watch for flicker. Keep an eye on GDI and USER objects during 100 openings of a dialog. Use it with the keyboard only. Switch the system between light, dark and high contrast while it runs. Take pictures with `PrintWindow(hwnd, dc, PW_RENDERFULLCONTENT)` and look at them, without taking over the user's mouse.
