//! Ghost has two windows. The one written in Blood is another program in the same folder, `ghost-ui.exe`, and this one opens it.

use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{w, BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM};
use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, OpenProcess, QueryFullProcessImageNameW, ReleaseMutex, WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging as wm;

/// The window of a running `ghost-ui.exe` from this folder, as soon as it can be seen.
fn window(ui: &Path) -> Option<HWND> {
    struct Look<'a>(&'a Path, Option<HWND>);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let look = &mut *(l.0 as *mut Look);
            let mut name = [0u16; 64];
            let n = wm::GetClassNameW(h, &mut name) as usize;
            if String::from_utf16_lossy(&name[..n]) != "BloodUiWindowClass" || !wm::IsWindowVisible(h).as_bool() {
                return true.into();
            }
            let mut pid = 0;
            wm::GetWindowThreadProcessId(h, Some(&mut pid));
            if path(pid).is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(look.0.as_os_str())) {
                look.1 = Some(h);
                return false.into();
            }
            true.into()
        }
    }
    let mut look = Look(ui, None);
    unsafe {
        let _ = wm::EnumWindows(Some(each), LPARAM(&mut look as *mut _ as isize));
    }
    look.1
}

fn path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut buf, mut n) = ([0u16; 1024], 1024);
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| String::from_utf16_lossy(&buf[..n as usize]).into())
    }
}

/// Opens the window in Blood, or brings the open one to the front. False when this program shall show its own.
pub fn open() -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let ui = me.with_file_name("ghost-ui.exe");
    let args: Vec<String> = std::env::args().collect();
    // Changing the window: the other one has to be gone, and its engine with it.
    if let Some(pid) = args.iter().position(|a| a == "--after").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok()) {
        unsafe {
            if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                WaitForSingleObject(p, 20_000);
                let _ = CloseHandle(p);
            }
        }
        let end = Instant::now() + Duration::from_secs(10);
        while window(&ui).is_some() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    if !ui.is_file() || !me.with_file_name("ghost-bridge.exe").is_file() {
        return false;
    }
    // Two clicks on the icon shall not open two.
    let once = unsafe { CreateMutexW(None, false, w!("Ghost opens its window")) };
    if let Ok(m) = once {
        unsafe { WaitForSingleObject(m, 20_000) };
    }
    let opened = start(&ui);
    if let Ok(m) = once {
        unsafe {
            let _ = ReleaseMutex(m);
            let _ = CloseHandle(m);
        }
    }
    opened
}

fn start(ui: &Path) -> bool {
    if let Some(h) = window(ui) {
        unsafe {
            if wm::IsIconic(h).as_bool() {
                let _ = wm::ShowWindow(h, wm::SW_RESTORE);
            }
            let _ = wm::SetForegroundWindow(h);
        }
        return true;
    }
    // The other window is open already, so that one comes to the front.
    if let Ok(m) = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("app.ghost.harness-sim")) } {
        let _ = unsafe { CloseHandle(m) };
        return false;
    }
    // Shift while it starts opens this one, in case the other can't draw on a computer.
    let shift = std::env::var_os("GHOST_QUIET").is_none() && unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) } < 0;
    let s = ghost_core::config::Settings::load();
    // Glass is see-through, which only this window can do. Whoever chose it keeps it, until they choose the other window.
    if shift || s.window == "web" || s.window.is_empty() && s.theme == "glass" {
        return false;
    }
    let Ok(mut c) = std::process::Command::new(ui).spawn() else { return false };
    unsafe {
        let _ = wm::AllowSetForegroundWindow(c.id());
    }
    let end = Instant::now() + Duration::from_secs(15);
    while Instant::now() < end {
        if window(ui).is_some() {
            return true;
        }
        unsafe { WaitForSingleObject(HANDLE(c.as_raw_handle()), 60) };
        if matches!(c.try_wait(), Ok(Some(_))) {
            break;
        }
    }
    // It didn't get as far as a window. Its engine ends with it, which takes a moment.
    let _ = c.kill();
    let _ = c.wait();
    std::thread::sleep(Duration::from_secs(1));
    false
}
