//! Input for one window that the rest of the desktop never notices.

use crate::win::*;
use std::thread::sleep;
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    Left,
    Right,
    Middle,
}

fn post(w: Win, msg: u32, wp: usize, lp: isize) -> bool {
    unsafe { PostMessageW(Some(w.h()), msg, WPARAM(wp), LPARAM(lp)) }.is_ok()
}

/// Waits until the window has handled what was sent, or gives up if it's busy.
pub fn settle(w: Win) {
    unsafe {
        SendMessageTimeoutW(w.h(), WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 400, None);
    }
}

/// Chromium builds its list of controls only after a screen reader introduces itself. This is that introduction.
pub fn wake_accessibility(w: Win) {
    for c in children(w).into_iter().chain([w]) {
        if class(c).starts_with("Chrome_") {
            unsafe {
                SendMessageTimeoutW(c.h(), WM_GETOBJECT, WPARAM(0), LPARAM(1), SMTO_ABORTIFHUNG, 300, None);
            }
        }
    }
}

pub fn press_button(w: Win) -> bool {
    post(w, BM_CLICK, 0, 0)
}

fn pack(x: i32, y: i32) -> isize {
    ((y as u16 as u32) << 16 | x as u16 as u32) as isize
}

fn client(w: Win, x: i32, y: i32) -> (i32, i32) {
    let mut p = POINT { x, y };
    unsafe {
        let _ = ScreenToClient(w.h(), &mut p);
    }
    (p.x, p.y)
}

/// The innermost control at a point on the desktop, looking only inside this app and ignoring what covers it.
pub fn control_at(main: Win, x: i32, y: i32) -> Win {
    let top = family(main).into_iter().rev().find(|w| frame(*w).has(x, y)).unwrap_or(main);
    let mut at = top;
    for _ in 0..24 {
        let (cx, cy) = client(at, x, y);
        let c = unsafe { ChildWindowFromPointEx(at.h(), POINT { x: cx, y: cy }, CWP_SKIPINVISIBLE | CWP_SKIPDISABLED | CWP_SKIPTRANSPARENT) };
        if c.is_invalid() || Win::from(c) == at {
            break;
        }
        at = c.into();
    }
    at
}

/// Whether Windows refuses messages from Ghost because the app runs with higher rights.
pub fn blocked(w: Win) -> bool {
    unsafe {
        SetLastError(ERROR_SUCCESS);
        PostMessageW(Some(w.h()), WM_NULL, WPARAM(0), LPARAM(0)).is_err_and(|e| e.code() == ERROR_ACCESS_DENIED.to_hresult())
    }
}

pub fn click(main: Win, x: i32, y: i32, button: Button, times: u32) -> Win {
    let w = control_at(main, x, y);
    let (cx, cy) = client(w, x, y);
    let lp = pack(cx, cy);
    let (down, up, dbl, held) = match button {
        Button::Left => (WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK, 1),
        Button::Right => (WM_RBUTTONDOWN, WM_RBUTTONUP, WM_RBUTTONDBLCLK, 2),
        Button::Middle => (WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MBUTTONDBLCLK, 16),
    };
    post(w, WM_MOUSEMOVE, 0, lp);
    sleep(Duration::from_millis(15));
    for i in 0..times {
        post(w, if i % 2 == 1 { dbl } else { down }, held, lp);
        sleep(Duration::from_millis(35));
        post(w, up, 0, lp);
        sleep(Duration::from_millis(30));
    }
    w
}

pub fn drag(main: Win, from: (i32, i32), to: (i32, i32), mut step: impl FnMut(i32, i32)) {
    let w = control_at(main, from.0, from.1);
    let at = |x, y| {
        let (cx, cy) = client(w, x, y);
        pack(cx, cy)
    };
    post(w, WM_MOUSEMOVE, 0, at(from.0, from.1));
    post(w, WM_LBUTTONDOWN, 1, at(from.0, from.1));
    let n = 24;
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let e = t * t * (3.0 - 2.0 * t);
        let (x, y) = (from.0 + ((to.0 - from.0) as f32 * e) as i32, from.1 + ((to.1 - from.1) as f32 * e) as i32);
        step(x, y);
        post(w, WM_MOUSEMOVE, 1, at(x, y));
        sleep(Duration::from_millis(14));
    }
    post(w, WM_LBUTTONUP, 0, at(to.0, to.1));
}

/// Positive scrolls down or right, in wheel notches.
pub fn wheel(main: Win, x: i32, y: i32, dx: i32, dy: i32) {
    let w = control_at(main, x, y);
    for (n, msg, sign) in [(dy, WM_MOUSEWHEEL, -1), (dx, WM_MOUSEHWHEEL, 1)] {
        for _ in 0..n.unsigned_abs().min(40) {
            let delta = (120 * n.signum() * sign) as i16 as u16 as usize;
            post(w, msg, delta << 16, pack(x, y));
            sleep(Duration::from_millis(12));
        }
    }
}

/// The control that has the keyboard inside the app, even while another app is in front.
pub fn focused(main: Win) -> Option<Win> {
    for w in family(main).into_iter().rev() {
        let (tid, _) = thread_pid(w);
        let mut g = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        if unsafe { GetGUIThreadInfo(tid, &mut g) }.is_ok() && !g.hwndFocus.is_invalid() {
            return Some(g.hwndFocus.into());
        }
    }
    None
}

/// The entries of a classic dropdown. Opening one needs the focus and it closes without it, so Ghost reads the list instead.
pub fn options(w: Win) -> Vec<String> {
    const CB_GETCOUNT: u32 = 0x0146;
    const CB_GETLBTEXT: u32 = 0x0148;
    const CB_GETLBTEXTLEN: u32 = 0x0149;
    unsafe {
        let ask = |m, i: usize, l: isize| SendMessageW(w.h(), m, Some(WPARAM(i)), Some(LPARAM(l))).0;
        (0..ask(CB_GETCOUNT, 0, 0).clamp(0, 60) as usize)
            .filter_map(|i| {
                let len = ask(CB_GETLBTEXTLEN, i, 0);
                let mut buf = vec![0u16; usize::try_from(len).ok().filter(|n| *n < 4096)? + 1];
                let n = ask(CB_GETLBTEXT, i, buf.as_mut_ptr() as isize);
                Some(String::from_utf16_lossy(&buf[..usize::try_from(n).ok()?.min(buf.len())]))
            })
            .collect()
    }
}

/// Picks an entry of a classic dropdown by its text and tells the app, as a click would.
pub fn choose(w: Win, text: &str) -> bool {
    const CB_FINDSTRING: u32 = 0x014C;
    const CB_FINDSTRINGEXACT: u32 = 0x0158;
    const CB_SETCURSEL: u32 = 0x014E;
    let t: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        let find = |m| SendMessageW(w.h(), m, Some(WPARAM(usize::MAX)), Some(LPARAM(t.as_ptr() as isize))).0;
        let at = Some(find(CB_FINDSTRINGEXACT)).filter(|i| *i >= 0).unwrap_or_else(|| find(CB_FINDSTRING));
        if at < 0 {
            return false;
        }
        SendMessageW(w.h(), CB_SETCURSEL, Some(WPARAM(at as usize)), None);
        let (id, parent) = (GetDlgCtrlID(w.h()) as usize & 0xffff, GetParent(w.h()).unwrap_or_default());
        for note in [9usize /* CBN_SELENDOK */, 1 /* CBN_SELCHANGE */] {
            post(parent.into(), WM_COMMAND, note << 16 | id, w.0);
        }
    }
    true
}

/// Edit controls insert at their own caret, which starts at the front.
pub fn caret_to_end(w: Win) {
    const EM_SETSEL: u32 = 0x00B1;
    unsafe {
        let len = SendMessageW(w.h(), WM_GETTEXTLENGTH, None, None).0;
        SendMessageW(w.h(), EM_SETSEL, Some(WPARAM(len as usize)), Some(LPARAM(len)));
    }
}

pub fn text(w: Win, s: &str) {
    for (i, u) in s.replace("\r\n", "\n").encode_utf16().enumerate() {
        match u {
            10 => {
                key(w, VK_RETURN, &[]);
            }
            9 => {
                key(w, VK_TAB, &[]);
            }
            _ => {
                post(w, WM_CHAR, u as usize, 1);
            }
        }
        if i % 8 == 7 {
            settle(w);
        }
        sleep(Duration::from_millis(2));
    }
}

fn key_lparam(vk: VIRTUAL_KEY, up: bool, alt: bool) -> isize {
    let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) };
    let extended = matches!(vk, VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_INSERT | VK_DELETE | VK_APPS);
    let mut l = 1u32 | scan << 16;
    if extended {
        l |= 1 << 24;
    }
    if alt {
        l |= 1 << 29;
    }
    if up {
        l |= 1 << 30 | 1 << 31;
    }
    l as i32 as isize
}

/// Presses a key with modifiers. Apps ask Windows whether Ctrl is down instead of reading it from the message,
/// so Ghost joins the app's input state for a moment and marks the modifier as held there. The user's own
/// keyboard state belongs to the window they're in and isn't affected.
pub fn key(w: Win, vk: VIRTUAL_KEY, mods: &[VIRTUAL_KEY]) {
    let (tid, _) = thread_pid(w);
    let me = unsafe { GetCurrentThreadId() };
    let joined = !mods.is_empty() && tid != me && unsafe { AttachThreadInput(me, tid, true) }.as_bool();
    let mut before = [0u8; 256];
    unsafe {
        if joined {
            let _ = GetKeyboardState(&mut before);
            let mut now = before;
            for m in mods {
                now[m.0 as usize] = 0x80;
                let left = match *m {
                    VK_CONTROL => VK_LCONTROL,
                    VK_SHIFT => VK_LSHIFT,
                    VK_MENU => VK_LMENU,
                    o => o,
                };
                now[left.0 as usize] = 0x80;
            }
            let _ = SetKeyboardState(&now);
        }
    }
    let alt = mods.contains(&VK_MENU) && !mods.contains(&VK_CONTROL);
    let (down, up) = if alt { (WM_SYSKEYDOWN, WM_SYSKEYUP) } else { (WM_KEYDOWN, WM_KEYUP) };
    post(w, down, vk.0 as usize, key_lparam(vk, false, alt));
    sleep(Duration::from_millis(if mods.is_empty() { 8 } else { 25 }));
    if !mods.is_empty() {
        settle(w);
    }
    post(w, up, vk.0 as usize, key_lparam(vk, true, alt));
    if joined {
        settle(w);
        unsafe {
            let _ = SetKeyboardState(&before);
            let _ = AttachThreadInput(me, tid, false);
        }
    }
}

/// Reads "ctrl+shift+s", "enter" or "f5".
pub fn parse_keys(s: &str) -> anyhow::Result<(Vec<VIRTUAL_KEY>, VIRTUAL_KEY)> {
    let mut parts: Vec<String> = s.trim().split('+').map(|p| p.trim().to_lowercase()).collect();
    if s.trim().ends_with("++") || s.trim() == "+" {
        parts.retain(|p| !p.is_empty());
        parts.push("+".into());
    }
    let last = parts.pop().filter(|p| !p.is_empty()).ok_or_else(|| anyhow::anyhow!("No key given."))?;
    let mods = parts
        .iter()
        .map(|p| match p.as_str() {
            "ctrl" | "control" | "cmd" => Ok(VK_CONTROL),
            "shift" => Ok(VK_SHIFT),
            "alt" => Ok(VK_MENU),
            "win" | "super" | "meta" => Err(anyhow::anyhow!("The Windows key acts on the whole desktop, so it isn't available.")),
            o => Err(anyhow::anyhow!("\"{o}\" isn't a modifier. Use ctrl, shift or alt.")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let vk = match last.as_str() {
        "enter" | "return" => VK_RETURN,
        "tab" => VK_TAB,
        "esc" | "escape" => VK_ESCAPE,
        "space" => VK_SPACE,
        "backspace" => VK_BACK,
        "delete" | "del" => VK_DELETE,
        "insert" => VK_INSERT,
        "home" => VK_HOME,
        "end" => VK_END,
        "pageup" | "pgup" => VK_PRIOR,
        "pagedown" | "pgdn" => VK_NEXT,
        "up" | "arrowup" => VK_UP,
        "down" | "arrowdown" => VK_DOWN,
        "left" | "arrowleft" => VK_LEFT,
        "right" | "arrowright" => VK_RIGHT,
        "menu" | "apps" => VK_APPS,
        k if k.starts_with('f') && k[1..].parse::<u16>().is_ok_and(|n| (1..=24).contains(&n)) => VIRTUAL_KEY(VK_F1.0 + k[1..].parse::<u16>()? - 1),
        k if k.chars().count() == 1 => {
            let c = k.chars().next().unwrap();
            let r = unsafe { VkKeyScanW(c as u16) };
            anyhow::ensure!(r != -1, "There is no \"{k}\" key on this keyboard. Use type for text.");
            VIRTUAL_KEY((r & 0xff) as u16)
        }
        k => anyhow::bail!("Unknown key \"{k}\"."),
    };
    Ok((mods, vk))
}

/// Real input, for apps that ignore everything else. The caller has the user's consent. This waits for a pause
/// in their own input, borrows the desktop, and puts focus and pointer back.
pub fn borrow_desktop<T>(main: Win, act: impl FnOnce() -> T) -> anyhow::Result<T> {
    let start = std::time::Instant::now();
    while idle_ms() < 900 {
        anyhow::ensure!(start.elapsed().as_secs() < 25, "The user is busy with the mouse and keyboard. Try again later.");
        sleep(Duration::from_millis(60));
    }
    let was_in = foreground();
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    give_focus(main);
    sleep(Duration::from_millis(90));
    anyhow::ensure!(family(main).contains(&foreground()), "Windows didn't let the app come to the front.");
    let out = act();
    sleep(Duration::from_millis(90));
    unsafe {
        let _ = SetCursorPos(p.x, p.y);
    }
    give_focus(was_in);
    Ok(out)
}

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn real_key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } }
}

pub fn real_click(x: i32, y: i32, button: Button, times: u32) {
    let (d, u) = match button {
        Button::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        Button::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        Button::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    };
    let m = |f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, ..Default::default() } } };
    unsafe {
        let _ = SetCursorPos(x, y);
    }
    sleep(Duration::from_millis(30));
    for _ in 0..times {
        send(&[m(d), m(u)]);
        sleep(Duration::from_millis(40));
    }
}

pub fn real_keys(vk: VIRTUAL_KEY, mods: &[VIRTUAL_KEY]) {
    let mut all: Vec<INPUT> = mods.iter().map(|m| real_key(*m, false)).collect();
    all.extend([real_key(vk, false), real_key(vk, true)]);
    all.extend(mods.iter().rev().map(|m| real_key(*m, true)));
    send(&all);
}

pub fn real_text(s: &str) {
    for u in s.encode_utf16() {
        if u == 10 {
            real_keys(VK_RETURN, &[]);
            continue;
        }
        let k = |up| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: u, dwFlags: if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE }, ..Default::default() } },
        };
        send(&[k(false), k(true)]);
        sleep(Duration::from_millis(3));
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_key_names() {
        assert_eq!(parse_keys("ctrl+shift+s").unwrap(), (vec![VK_CONTROL, VK_SHIFT], VK_S));
        assert_eq!(parse_keys("Enter").unwrap().1, VK_RETURN);
        assert_eq!(parse_keys("F5").unwrap().1, VK_F5);
        assert!(parse_keys("win+r").is_err() && parse_keys("banana").is_err() && parse_keys("").is_err());
    }
}
