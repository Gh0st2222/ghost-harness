//! The few things today's functions expect of their window, for a window in another program.

use crate::App;
use std::ops::Deref;
use std::sync::{Arc, OnceLock};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging as wm;

pub struct Inner {
    pub app: OnceLock<App>,
    pub out: crate::Out,
}

#[derive(Clone)]
pub struct AppHandle(pub Arc<Inner>);

pub struct State<'a, T>(&'a T);
impl<T> Deref for State<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0
    }
}

pub trait Manager {
    fn state<T>(&self) -> State<'_, App>;
    fn get_webview_window(&self, name: &str) -> Option<WebviewWindow>;
}
impl Manager for AppHandle {
    fn state<T>(&self) -> State<'_, App> {
        State(self.0.app.get().expect("used before the start"))
    }
    fn get_webview_window(&self, _: &str) -> Option<WebviewWindow> {
        Some(WebviewWindow(crate::system::window()))
    }
}

pub trait Emitter {
    fn emit<S: serde::Serialize>(&self, name: &str, what: S) -> Result<(), String>;
}
impl Emitter for AppHandle {
    fn emit<S: serde::Serialize>(&self, name: &str, what: S) -> Result<(), String> {
        self.0.out.event(name, serde_json::to_value(what).map_err(|e| e.to_string())?);
        Ok(())
    }
}

pub struct Heard(String);
impl Heard {
    pub fn payload(&self) -> &str {
        &self.0
    }
}
pub trait Listener {
    fn listen(&self, _name: &str, _f: impl Fn(Heard) + Send + 'static) {}
}
impl Listener for AppHandle {}

impl AppHandle {
    /// The window closes, and that ends this program too.
    pub fn exit(&self, _: i32) {
        self.0.out.event("quit", serde_json::Value::Null);
    }
}

pub enum UserAttentionType {
    Informational,
}

/// 0 while the window isn't there yet.
pub struct WebviewWindow(pub isize);
impl WebviewWindow {
    fn h(&self) -> HWND {
        HWND(self.0 as _)
    }
    pub fn show(&self) -> Result<(), String> {
        unsafe { let _ = wm::ShowWindow(self.h(), wm::SW_SHOW); }
        Ok(())
    }
    pub fn unminimize(&self) -> Result<(), String> {
        unsafe {
            if wm::IsIconic(self.h()).as_bool() {
                let _ = wm::ShowWindow(self.h(), wm::SW_RESTORE);
            }
        }
        Ok(())
    }
    pub fn set_focus(&self) -> Result<(), String> {
        unsafe { let _ = wm::SetForegroundWindow(self.h()); }
        Ok(())
    }
    pub fn is_focused(&self) -> Result<bool, String> {
        Ok(self.0 != 0 && unsafe { wm::GetForegroundWindow() } == self.h())
    }
    pub fn request_user_attention(&self, _: Option<UserAttentionType>) -> Result<(), String> {
        let f = wm::FLASHWINFO { cbSize: size_of::<wm::FLASHWINFO>() as u32, hwnd: self.h(), dwFlags: wm::FLASHW_TRAY | wm::FLASHW_TIMERNOFG, uCount: 0, dwTimeout: 0 };
        unsafe { let _ = wm::FlashWindowEx(&f); }
        Ok(())
    }
    pub fn set_effects(&self, _: Option<()>) -> Result<(), String> {
        Ok(())
    }
}

pub mod window {
    pub struct Color(pub u8, pub u8, pub u8, pub u8);
    pub enum Effect {
        Acrylic,
    }
    /// The new window makes its own glass.
    pub struct EffectsBuilder;
    impl EffectsBuilder {
        pub fn new() -> Self {
            Self
        }
        pub fn effect(self, _: Effect) -> Self {
            self
        }
        pub fn color(self, c: Color) -> Self {
            let Color(..) = c;
            self
        }
        pub fn build(self) {}
    }
}

pub mod ipc {
    pub struct Invoke;
}

pub mod async_runtime {
    pub use tokio::spawn;
    pub use tokio::task::spawn_blocking;
}

macro_rules! generate_handler {
    ($($t:tt)*) => { |_| true };
}
pub(crate) use generate_handler;
