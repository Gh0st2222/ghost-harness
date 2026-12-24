//! Keeps simulated input away from the user's real pointer.
//!
//! For some old controls, UI Automation "invokes" by moving the real mouse and clicking. While a shield is up,
//! simulated mouse events are dropped before they reach the desktop. The user's own mouse is not affected.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

static DROPPED: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn filter(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 && (*(l.0 as *const MSLLHOOKSTRUCT)).flags & LLMHF_INJECTED != 0 {
        DROPPED.fetch_add(1, Ordering::SeqCst);
        return LRESULT(1);
    }
    CallNextHookEx(None, code, w, l)
}

pub struct Shield {
    thread: Option<(u32, JoinHandle<()>)>,
    before: u32,
}

impl Shield {
    pub fn up() -> Self {
        let before = DROPPED.load(Ordering::SeqCst);
        let (tx, rx) = channel();
        let h = std::thread::spawn(move || unsafe {
            let mut m = MSG::default();
            // Asking for a message creates the queue that the closing signal needs.
            let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
            let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(filter), None, 0);
            let _ = tx.send((GetCurrentThreadId(), hook.is_ok()));
            while GetMessageW(&mut m, None, 0, 0).as_bool() {}
            if let Ok(h) = hook {
                let _ = UnhookWindowsHookEx(h);
            }
        });
        let id = rx.recv().map(|r| r.0).unwrap_or(0);
        Self { thread: Some((id, h)), before }
    }

    /// Whether something tried to use the real mouse since the shield went up.
    pub fn hit(&self) -> bool {
        DROPPED.load(Ordering::SeqCst) != self.before
    }
}

impl Drop for Shield {
    fn drop(&mut self) {
        if let Some((id, h)) = self.thread.take() {
            unsafe {
                let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
            let _ = h.join();
        }
    }
}
