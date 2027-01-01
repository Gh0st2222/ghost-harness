//! Opens links, files and folders with Windows itself.

use crate::tauri::AppHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

pub struct Opener;
pub trait OpenerExt {
    fn opener(&self) -> Opener {
        Opener
    }
}
impl OpenerExt for AppHandle {}

fn open(what: &str) -> Result<(), String> {
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if r.0 as isize > 32 { Ok(()) } else { Err(format!("Windows couldn't open {what}.")) }
}

impl Opener {
    pub fn open_path(&self, path: impl AsRef<str>, _: Option<&str>) -> Result<(), String> {
        open(path.as_ref())
    }
    pub fn open_url(&self, url: impl AsRef<str>, _: Option<&str>) -> Result<(), String> {
        open(url.as_ref())
    }
    pub fn reveal_item_in_dir(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let p = path.as_ref().to_string_lossy().replace('/', "\\");
        // A quote can't be part of a path on Windows, so this can't add anything.
        std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", p.replace('"', ""))).spawn().map(drop).map_err(|e| e.to_string())
    }
}
