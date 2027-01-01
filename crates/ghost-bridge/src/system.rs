//! What Windows has to be asked for: the window of the other program, its dialogs, pictures in the clipboard, and the stop key.

use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{CloseHandle, HGLOBAL, HWND, LPARAM};
use windows::Win32::System::{DataExchange as clip, Diagnostics::ToolHelp as th, Memory as mem, Threading::GetCurrentProcessId};
use windows::Win32::UI::{Input::KeyboardAndMouse as kb, WindowsAndMessaging as wm};

static WINDOW: AtomicIsize = AtomicIsize::new(0);

fn parent() -> u32 {
    unsafe {
        let Ok(s) = th::CreateToolhelp32Snapshot(th::TH32CS_SNAPPROCESS, 0) else { return 0 };
        let (me, mut e, mut found) = (GetCurrentProcessId(), th::PROCESSENTRY32W { dwSize: size_of::<th::PROCESSENTRY32W>() as u32, ..Default::default() }, 0);
        let mut more = th::Process32FirstW(s, &mut e).is_ok();
        while more && found == 0 {
            if e.th32ProcessID == me {
                found = e.th32ParentProcessID;
            }
            more = th::Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        found
    }
}

/// The window of the program that started this one.
pub fn window() -> isize {
    let known = WINDOW.load(Ordering::Relaxed);
    if known != 0 {
        return known;
    }
    unsafe extern "system" fn each(h: HWND, want: LPARAM) -> BOOL {
        let (mut pid, mut name) = (0, [0u16; 64]);
        wm::GetWindowThreadProcessId(h, Some(&mut pid));
        let n = wm::GetClassNameW(h, &mut name) as usize;
        if pid as isize == want.0 && String::from_utf16_lossy(&name[..n]) == "BloodUiWindowClass" {
            WINDOW.store(h.0 as isize, Ordering::Relaxed);
            return false.into();
        }
        true.into()
    }
    unsafe { let _ = wm::EnumWindows(Some(each), LPARAM(parent() as isize)); }
    WINDOW.load(Ordering::Relaxed)
}

pub fn minimized() -> bool {
    unsafe { wm::IsIconic(HWND(window() as _)) }.as_bool()
}

pub fn minimize() {
    unsafe { let _ = wm::ShowWindow(HWND(window() as _), wm::SW_MINIMIZE); }
}

/// The taskbar sees one Ghost, whichever window is open, and pins the program that opens the right one.
pub fn name_window() {
    use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand, PKEY_AppUserModel_RelaunchDisplayNameResource, PKEY_AppUserModel_RelaunchIconResource};
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::UI::Shell::{PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow}};
    let Some(app) = std::env::current_exe().ok().map(|e| e.with_file_name("ghost-app.exe")).filter(|a| a.is_file()) else { return };
    for _ in 0..100 {
        if window() != 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let set = || -> windows::core::Result<()> {
        unsafe {
            let s: IPropertyStore = SHGetPropertyStoreForWindow(HWND(window() as _))?;
            let app = app.display();
            // The name has to be the last one: Windows reads the others when it changes.
            s.SetValue(&PKEY_AppUserModel_RelaunchCommand, &PROPVARIANT::from(format!("\"{app}\"").as_str()))?;
            s.SetValue(&PKEY_AppUserModel_RelaunchDisplayNameResource, &PROPVARIANT::from("Ghost"))?;
            s.SetValue(&PKEY_AppUserModel_RelaunchIconResource, &PROPVARIANT::from(format!("{app},0").as_str()))?;
            s.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from("app.ghost.harness"))
        }
    };
    let _ = set();
}

struct Owner;
impl raw_window_handle::HasWindowHandle for Owner {
    fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        let h = std::num::NonZeroIsize::new(window()).ok_or(raw_window_handle::HandleError::Unavailable)?;
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(raw_window_handle::Win32WindowHandle::new(h).into()) })
    }
}
impl raw_window_handle::HasDisplayHandle for Owner {
    fn display_handle(&self) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        Ok(raw_window_handle::DisplayHandle::windows())
    }
}

/// "folder", "pictures" or "save". The tests say what would be chosen, so no dialog opens on somebody's screen.
pub fn choose(what: &str, title: &str, name: &str) -> Vec<String> {
    if let Ok(p) = std::env::var("GHOST_CHOOSE") {
        return p.split('|').filter(|p| !p.is_empty()).map(String::from).collect();
    }
    let mut d = rfd::FileDialog::new().set_title(title);
    if window() != 0 {
        d = d.set_parent(&Owner);
    }
    let got = match what {
        "folder" => d.pick_folder().into_iter().collect(),
        "save" => d.set_file_name(name).add_filter("Markdown", &["md"]).save_file().into_iter().collect(),
        _ => d.add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "gif", "bmp"]).pick_files().unwrap_or_default(),
    };
    got.iter().map(|p| p.to_string_lossy().to_string()).collect()
}

/// A picture that was copied, as a PNG file in memory.
pub fn copied() -> Option<Vec<u8>> {
    if let Some(p) = std::env::var_os("GHOST_COPIED") {
        return std::fs::read(p).ok();
    }
    unsafe {
        clip::OpenClipboard(None).ok()?;
        let take = |format: u32| -> Option<Vec<u8>> {
            let h = HGLOBAL(clip::GetClipboardData(format).ok()?.0);
            let p = mem::GlobalLock(h) as *const u8;
            if p.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(p, mem::GlobalSize(h)).to_vec();
            let _ = mem::GlobalUnlock(h);
            Some(v)
        };
        let got = take(clip::RegisterClipboardFormatW(w!("PNG"))).or_else(|| {
            // A bitmap without the 14 bytes a file starts with.
            let dib = take(8)?;
            let n = |at: usize| dib.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
            let (head, bits, how, used) = (n(0)?, u16::from_le_bytes(dib.get(14..16)?.try_into().unwrap()), n(16)?, n(32)?);
            let colors = if used > 0 { used } else if bits <= 8 { 1 << bits } else { 0 };
            let start = 14 + head + colors * 4 + if how == 3 && head == 40 { 12 } else { 0 };
            let mut file = b"BM".to_vec();
            file.extend((14 + dib.len() as u32).to_le_bytes());
            file.extend([0; 4]);
            file.extend(start.to_le_bytes());
            file.extend(&dib);
            let mut png = std::io::Cursor::new(vec![]);
            image::load_from_memory(&file).ok()?.write_to(&mut png, image::ImageFormat::Png).ok()?;
            Some(png.into_inner())
        });
        let _ = clip::CloseClipboard();
        got
    }
}

/// Ctrl+Alt+Esc from anywhere. False when another program holds it.
pub fn stop_key(hit: impl Fn() + Send + 'static) -> bool {
    let (tell, got) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let ok = kb::RegisterHotKey(None, 1, kb::MOD_CONTROL | kb::MOD_ALT | kb::MOD_NOREPEAT, kb::VK_ESCAPE.0 as u32).is_ok();
        let _ = tell.send(ok);
        let mut m = wm::MSG::default();
        while ok && wm::GetMessageW(&mut m, None, 0, 0).as_bool() {
            if m.message == wm::WM_HOTKEY {
                hit();
            }
        }
    });
    got.recv().unwrap_or(false)
}
