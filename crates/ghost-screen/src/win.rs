//! Finding windows, and the few things Ghost may do to them without disturbing the user.

use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Win(pub isize);

impl Win {
    pub fn h(self) -> HWND {
        HWND(self.0 as _)
    }
}
impl From<HWND> for Win {
    fn from(h: HWND) -> Self {
        Win(h.0 as isize)
    }
}

pub fn ask_to_close(w: Win) {
    unsafe {
        let _ = PostMessageW(Some(w.h()), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct WindowInfo {
    pub id: isize,
    pub title: String,
    /// Executable name without ".exe", lower case.
    pub app: String,
    pub pid: u32,
    pub minimized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn has(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }
    pub fn union(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect { x, y, w: (self.x + self.w).max(o.x + o.w) - x, h: (self.y + self.h).max(o.y + o.h) - y }
    }
}

impl From<RECT> for Rect {
    fn from(r: RECT) -> Self {
        Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
    }
}

/// Never offered to the agent, whatever the user's settings say.
const NEVER: &[&str] = &[
    "ghost", "ghost-app", "keepass", "keepassxc", "1password", "bitwarden", "dashlane", "lastpass", "nordpass", "protonpass", "consent", "credentialuibroker", "logonui", "lockapp", "securityhealthhost", "sechealthui", "windowsterminal-admin",
];

pub fn is_forbidden(app: &str) -> bool {
    NEVER.contains(&app)
}

pub fn title(w: Win) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(w.h(), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn class(w: Win) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(w.h(), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

pub fn thread_pid(w: Win) -> (u32, u32) {
    let mut pid = 0;
    let tid = unsafe { GetWindowThreadProcessId(w.h(), Some(&mut pid)) };
    (tid, pid)
}

pub fn exe(pid: u32) -> String {
    program(pid).file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// The file a process runs. Empty when it can't be found out.
pub fn program(pid: u32) -> PathBuf {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return PathBuf::new() };
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if ok { String::from_utf16_lossy(&buf[..n as usize]).into() } else { PathBuf::new() }
    }
}

/// Store apps run inside a shared frame process, so the real program is a child of the window.
pub fn app_of(w: Win) -> (String, u32) {
    let (_, pid) = thread_pid(w);
    let name = exe(pid);
    if name == "applicationframehost" {
        for c in children(w) {
            let (_, p) = thread_pid(c);
            if p != pid {
                return (exe(p), p);
            }
        }
    }
    (name, pid)
}

pub fn children(w: Win) -> Vec<Win> {
    let mut out: Vec<Win> = vec![];
    unsafe {
        let _ = EnumChildWindows(Some(w.h()), Some(collect), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

unsafe extern "system" fn collect(h: HWND, p: LPARAM) -> BOOL {
    (*(p.0 as *mut Vec<Win>)).push(h.into());
    true.into()
}

/// Top-level windows, front to back.
pub fn top_level() -> Vec<Win> {
    let mut out: Vec<Win> = vec![];
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

pub fn visible(w: Win) -> bool {
    unsafe {
        if !IsWindowVisible(w.h()).as_bool() {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(w.h(), DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        cloaked == 0
    }
}

pub fn exists(w: Win) -> bool {
    unsafe { IsWindow(Some(w.h())).as_bool() }
}

pub fn minimized(w: Win) -> bool {
    unsafe { IsIconic(w.h()).as_bool() }
}

pub fn windows() -> Vec<WindowInfo> {
    top_level()
        .into_iter()
        .filter(|w| visible(*w))
        .filter_map(|w| {
            let ex = unsafe { GetWindowLongW(w.h(), GWL_EXSTYLE) } as u32;
            let t = title(w);
            if t.is_empty() || ex & WS_EX_TOOLWINDOW.0 != 0 || matches!(class(w).as_str(), "Progman" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow") {
                return None;
            }
            let (app, pid) = app_of(w);
            let r = frame(w);
            if app.is_empty() || (!minimized(w) && (r.w < 40 || r.h < 40)) || pid == std::process::id() {
                return None;
            }
            Some(WindowInfo { id: w.0, title: t, app, pid, minimized: minimized(w) })
        })
        .collect()
}

/// The visible frame. The plain window rectangle includes an invisible border.
pub fn frame(w: Win) -> Rect {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(w.h(), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, std::mem::size_of::<RECT>() as u32).is_err() || r.right <= r.left {
            let _ = GetWindowRect(w.h(), &mut r);
        }
    }
    r.into()
}

pub fn outer(w: Win) -> Rect {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(w.h(), &mut r);
    }
    r.into()
}

/// The window with its dialogs, menus and drop-downs, back to front. These are separate windows to
/// Windows but one app to the person looking at it.
pub fn family(main: Win) -> Vec<Win> {
    let (tid, pid) = thread_pid(main);
    let (_, inner) = app_of(main);
    let mut out: Vec<Win> = top_level()
        .into_iter()
        .filter(|w| *w != main && visible(*w) && !minimized(*w))
        .filter(|w| {
            let (t, p) = thread_pid(*w);
            if p != pid && p != inner {
                return false;
            }
            let mut owner = *w;
            for _ in 0..8 {
                let Ok(o) = (unsafe { GetWindow(owner.h(), GW_OWNER) }) else { break };
                if o.is_invalid() {
                    break;
                }
                owner = o.into();
                if owner == main {
                    return true;
                }
            }
            let popup = matches!(class(*w).as_str(), "#32768" | "ComboLBox" | "Xaml_WindowedPopupClass" | "Microsoft.UI.Content.PopupWindowSiteBridge");
            popup && t == tid || popup && p == inner
        })
        .filter(|w| {
            let r = frame(*w);
            r.w > 8 && r.h > 8
        })
        .collect();
    out.push(main);
    out.reverse();
    out
}

pub fn foreground() -> Win {
    unsafe { GetForegroundWindow() }.into()
}

/// Milliseconds since the person last touched the mouse or keyboard.
pub fn idle_ms() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        let _ = GetLastInputInfo(&mut i);
        GetTickCount().wrapping_sub(i.dwTime)
    }
}

/// Gives the keyboard focus back to the window the user was in. Returns whether Windows agreed.
pub fn give_focus(w: Win) -> bool {
    if foreground() == w {
        return true;
    }
    if !exists(w) {
        return false;
    }
    unsafe {
        let (me, (theirs, _)) = (GetCurrentThreadId(), thread_pid(foreground()));
        let joined = theirs != 0 && theirs != me && AttachThreadInput(me, theirs, true).as_bool();
        let _ = SetForegroundWindow(w.h());
        if joined {
            let _ = AttachThreadInput(me, theirs, false);
        }
        if foreground() != w {
            // Windows only lets the program with the latest input change the front window. Releasing a key that
            // doesn't exist counts as input and does nothing else.
            let nothing = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: KEYEVENTF_KEYUP, ..Default::default() } } };
            SendInput(&[nothing], std::mem::size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(w.h());
        }
    }
    foreground() == w
}

/// Un-minimizes without activating, behind whatever the user is looking at.
pub fn reveal_behind(w: Win) {
    unsafe {
        if minimized(w) {
            let _ = ShowWindow(w.h(), SW_SHOWNOACTIVATE);
        }
        put_behind(w);
    }
}

pub fn put_behind(w: Win) {
    let front = foreground();
    if front.0 != 0 && front != w {
        unsafe {
            let _ = SetWindowPos(w.h(), Some(front.h()), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Chrome, Edge and Electron programs carry their resources in .pak files next to the program or in a version folder.
fn is_chromium(target: &str) -> bool {
    let p = Path::new(target);
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    if matches!(stem.as_str(), "msedge" | "chrome" | "brave" | "vivaldi") {
        return true;
    }
    p.parent().is_some_and(|d| d.join("chrome_100_percent.pak").is_file())
}

/// Whether other windows hide this one completely.
pub fn covered(w: Win) -> bool {
    let r = frame(w);
    unsafe {
        let rest = CreateRectRgn(r.x, r.y, r.x + r.w, r.y + r.h);
        let mut empty = false;
        for o in top_level() {
            if o == w {
                break;
            }
            let ex = GetWindowLongW(o.h(), GWL_EXSTYLE) as u32;
            if !visible(o) || minimized(o) || ex & (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) != 0 {
                continue;
            }
            let f = frame(o);
            let cover = CreateRectRgn(f.x, f.y, f.x + f.w, f.y + f.h);
            empty = CombineRgn(Some(rest), Some(rest), Some(cover), RGN_DIFF) == NULLREGION;
            let _ = DeleteObject(cover.into());
            if empty {
                break;
            }
        }
        let _ = DeleteObject(rest.into());
        empty
    }
}

/// Starts a program without letting it take the focus, and returns its window.
pub fn launch(target: &str, args: &str, guard: &crate::guard::Guard) -> anyhow::Result<WindowInfo> {
    let before = shown();
    guard.launching(Some(before.clone()));
    let result = start(target, args, &before);
    // Programs like to come forward again once they finish loading.
    let g = guard.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        g.launching(None);
    });
    result
}

fn shown() -> HashSet<isize> {
    top_level().iter().filter(|w| visible(**w)).map(|w| w.0).collect()
}

/// Chromium stops drawing when another window covers it. The agent's windows usually are covered.
fn keep_drawing(target: &str, args: &str) -> String {
    if !is_chromium(target) {
        return args.into();
    }
    // Only the last --disable-features counts, so join an existing one.
    const KEEP: &str = "--disable-features=CalculateNativeWinOcclusion";
    let args = if args.contains("--disable-features=") { args.replace("--disable-features=", &format!("{KEEP},")) } else { format!("{KEEP} {args}") };
    format!("--force-renderer-accessibility --disable-backgrounding-occluded-windows --disable-renderer-backgrounding {args}")
}

fn start(target: &str, args: &str, before: &HashSet<isize>) -> anyhow::Result<WindowInfo> {
    let (file, params) = (wide(target), wide(&keep_drawing(target, args)));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_SHOWNOACTIVATE.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info) }.map_err(|e| anyhow::anyhow!("Windows couldn't start \"{target}\": {}", e.message()))?;
    let pid = unsafe {
        let p = GetProcessId(info.hProcess);
        if !info.hProcess.is_invalid() {
            let _ = CloseHandle(info.hProcess);
        }
        p
    };
    let w = first_window(target, pid, || (windows().into_iter().filter(|w| !before.contains(&w.id)).collect(), true))?;
    std::thread::sleep(std::time::Duration::from_millis(250));
    put_behind(Win(w.id));
    Ok(w)
}

/// Waits for the window of a program that was just started. `new` returns the windows that weren't there before,
/// and whether any of them will do after a while.
fn first_window(target: &str, pid: u32, new: impl Fn() -> (Vec<WindowInfo>, bool)) -> anyhow::Result<WindowInfo> {
    let stem = Path::new(target).file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let start = std::time::Instant::now();
    while start.elapsed().as_secs() < 20 {
        std::thread::sleep(std::time::Duration::from_millis(80));
        let (mut new, any) = new();
        // The app that started is best. After two seconds, any new window will do, since many programs hand over to another process.
        let pick = new.iter().position(|w| w.pid == pid || w.app.contains(&stem) || stem.contains(&w.app)).or_else(|| (any && !new.is_empty() && start.elapsed().as_millis() > 2000).then_some(0));
        if let Some(i) = pick {
            return Ok(new.swap_remove(i));
        }
    }
    anyhow::bail!("\"{target}\" started but showed no new window. It may already be open: list the windows.")
}

/// Starts a program on the hidden desktop. The calling thread has to be there already.
pub fn launch_hidden(target: &str, args: &str, desk: &'static crate::desk::Desk) -> anyhow::Result<WindowInfo> {
    let others = || std::thread::scope(|s| s.spawn(windows).join().unwrap_or_default());
    let (before, outside) = (shown(), others().iter().map(|w| w.id).collect::<HashSet<_>>());
    let pid = desk.open(target, &keep_drawing(target, args))?;
    let stem = Path::new(target).file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    first_window(target, pid, || {
        let here: Vec<WindowInfo> = windows().into_iter().filter(|w| !before.contains(&w.id)).collect();
        if !here.is_empty() {
            return (here, true);
        }
        // Windows opens apps from the Store on the user's desktop, whoever asks. What else opens there now is the user's own.
        (others().into_iter().filter(|w| !outside.contains(&w.id) && (w.pid == pid || w.app.contains(&stem) || stem.contains(&w.app))).collect(), false)
    })
}

pub fn put_directly_behind(w: Win, front: Win) {
    unsafe {
        let _ = SetWindowPos(w.h(), Some(front.h()), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// The top-level window below the mouse pointer.
pub fn under_pointer() -> Win {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        Win::from(GetAncestor(WindowFromPoint(p), GA_ROOT))
    }
}
