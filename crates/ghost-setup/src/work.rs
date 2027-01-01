//! Putting Ghost on the computer and taking it off again. Only for the signed-in user, so no administrator is needed.

use crate::pack::{self, Cancelled};
use anyhow::{bail, ensure, Context};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::{w, Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Credentials::*;
use windows::Win32::Security::WinTrust::*;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;

pub const APP: &str = "ghost-app.exe";
/// The name Windows knows Ghost by, for its notifications and its place in the taskbar.
const ID: &str = "app.ghost.harness";
const LIST: &str = "files.txt";
const SITE: &str = "https://github.com/Gh0st2222/ghost-harness";

/// Where things go on this computer. Tests use a folder and a registry key of their own.
#[derive(Clone)]
pub struct Place {
    pub local: PathBuf,
    pub programs: PathBuf,
    pub desktop: PathBuf,
    /// Sessions, settings and copies of projects.
    pub home: PathBuf,
    /// Below HKEY_CURRENT_USER.
    pub keys: String,
    pub test: bool,
}

fn known(id: &windows::core::GUID) -> anyhow::Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(s?.into())
    }
}

impl Place {
    pub fn here() -> anyhow::Result<Self> {
        if let Some(t) = std::env::var_os("GHOST_SETUP_TEST") {
            return Ok(Self::test(Path::new(&t)));
        }
        Ok(Self {
            local: known(&FOLDERID_LocalAppData)?,
            programs: known(&FOLDERID_Programs)?,
            desktop: known(&FOLDERID_Desktop)?,
            home: std::env::var_os("GHOST_HOME").map(PathBuf::from).map_or_else(|| known(&FOLDERID_Profile).map(|p| p.join(".ghost")), Ok)?,
            keys: "Software".into(),
            test: false,
        })
    }

    pub fn test(t: &Path) -> Self {
        let name: String = t.to_string_lossy().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        for d in ["Local", "Programs", "Desktop", "Home"] {
            let _ = std::fs::create_dir_all(t.join(d));
        }
        Self { local: t.join("Local"), programs: t.join("Programs"), desktop: t.join("Desktop"), home: t.join("Home"), keys: format!("Software\\GhostSetupTest\\{name}"), test: true }
    }

    fn uninstall_key(&self) -> String {
        format!("{}\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Ghost", self.keys)
    }
    fn own_key(&self) -> String {
        format!("{}\\ghost\\Ghost", self.keys)
    }
    fn id_key(&self) -> String {
        format!("{}\\Classes\\AppUserModelId\\{ID}", self.keys)
    }
    pub fn link(&self) -> PathBuf {
        self.programs.join("Ghost.lnk")
    }
    pub fn desktop_link(&self) -> PathBuf {
        self.desktop.join("Ghost.lnk")
    }

    /// The version that is installed, and where.
    pub fn installed(&self) -> Option<(String, PathBuf)> {
        let k = self.uninstall_key();
        let dir = read(&k, "InstallLocation").map(|d| PathBuf::from(d.trim_matches('"'))).filter(|d| d.join(APP).is_file())?;
        Some((read(&k, "DisplayVersion").unwrap_or_default(), dir))
    }

    /// The folder to suggest.
    pub fn usual(&self) -> PathBuf {
        self.installed().map_or_else(|| self.local.join("Ghost"), |(_, d)| d)
    }
}

/// A folder that holds other things gets a folder for Ghost inside.
pub fn fit(dir: &Path) -> PathBuf {
    let empty = std::fs::read_dir(dir).map_or(true, |mut d| d.next().is_none());
    if empty || dir.join(APP).is_file() || dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("ghost")) { dir.into() } else { dir.join("Ghost") }
}

// ---- registry

fn read(key: &str, name: &str) -> Option<String> {
    unsafe {
        let mut buf = vec![0u16; 2048];
        let mut size = (buf.len() * 2) as u32;
        RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)).ok().ok()?;
        Some(String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
    }
}
fn write(key: &str, name: &str, text: &str) -> anyhow::Result<()> {
    let v: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe { Ok(RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(v.as_ptr() as *const _), (v.len() * 2) as u32).ok()?) }
}
fn write_number(key: &str, name: &str, n: u32) -> anyhow::Result<()> {
    unsafe { Ok(RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_DWORD.0, Some(&n as *const u32 as *const _), 4).ok()?) }
}
fn forget(key: &str) {
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key));
    }
}

// ---- shortcuts

/// COM for the current thread, for as long as it lives.
pub struct Com;
impl Com {
    pub fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        }
        Self
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn shortcut(at: &Path, to: &Path) -> anyhow::Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(to))?;
        l.SetWorkingDirectory(&HSTRING::from(to.parent().unwrap()))?;
        l.SetDescription(w!("Ghost, an agent that works on your computer"))?;
        let s: IPropertyStore = l.cast()?;
        s.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(ID))?;
        s.Commit()?;
        std::fs::create_dir_all(at.parent().unwrap())?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)?;
        Ok(())
    }
}

pub fn target(at: &Path) -> Option<PathBuf> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(at), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        l.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        Some(String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0)?]).into())
    }
}

/// Windows may write the same folder with other capitals, for example in a shortcut.
fn low(p: &Path) -> PathBuf {
    p.to_string_lossy().to_lowercase().into()
}

// ---- running programs

/// Programs that run from this folder.
pub fn running(dir: &Path) -> Vec<(u32, PathBuf)> {
    let mut out = vec![];
    let low = dir.to_string_lossy().to_lowercase();
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all, &mut e).is_ok();
        while more {
            if e.th32ProcessID != std::process::id() {
                if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID) {
                    let mut buf = [0u16; 1024];
                    let mut n = buf.len() as u32;
                    if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok() {
                        let path = String::from_utf16_lossy(&buf[..n as usize]);
                        if Path::new(&path.to_lowercase()).starts_with(&low) {
                            out.push((e.th32ProcessID, path.into()));
                        }
                    }
                    let _ = CloseHandle(p);
                }
            }
            more = Process32NextW(all, &mut e).is_ok();
        }
        let _ = CloseHandle(all);
    }
    out
}

/// Waits until a program has ended.
pub fn wait_for(pid: u32, limit: Duration) {
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(p, limit.as_millis() as u32);
            let _ = CloseHandle(p);
        }
    }
}

// ---- WebView2

/// Ghost draws its window with it. Windows 11 always has it, Windows 10 nearly always.
pub fn has_webview() -> bool {
    const CLIENT: &str = "Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [(HKEY_LOCAL_MACHINE, format!("SOFTWARE\\WOW6432Node\\{CLIENT}")), (HKEY_LOCAL_MACHINE, format!("SOFTWARE\\{CLIENT}")), (HKEY_CURRENT_USER, format!("Software\\{CLIENT}"))].iter().any(|(root, key)| unsafe {
        let mut buf = [0u16; 64];
        let mut size = 128u32;
        RegGetValueW(*root, &HSTRING::from(key.as_str()), w!("pv"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)).is_ok() && size > 4 && String::from_utf16_lossy(&buf[..size as usize / 2 - 1]) != "0.0.0.0"
    })
}

/// Microsoft's own small installer for it, checked to be signed.
fn fetch_webview() -> anyhow::Result<PathBuf> {
    let to = std::env::temp_dir().join(format!("ghost-webview2-{}.exe", std::process::id()));
    unsafe { URLDownloadToFileW(None, w!("https://go.microsoft.com/fwlink/p/?LinkId=2124703"), &HSTRING::from(to.as_path()), 0, None) }.context("Ghost draws its window with Microsoft's WebView2, which this computer doesn't have. It couldn't be downloaded. Check your internet connection")?;
    ensure!(signed(&to), "The download of Microsoft's WebView2 isn't genuine, so it wasn't started.");
    Ok(to)
}

fn get_webview() -> anyhow::Result<()> {
    let to = fetch_webview()?;
    let done = std::process::Command::new(&to).args(["/silent", "/install"]).status();
    let _ = std::fs::remove_file(&to);
    ensure!(done?.success() || has_webview(), "Microsoft's WebView2 couldn't be installed. Ghost needs it to draw its window.");
    Ok(())
}

/// Whether a trusted signature covers the file, and Microsoft made it.
fn signed(file: &Path) -> bool {
    unsafe {
        let path = HSTRING::from(file);
        let mut f = WINTRUST_FILE_INFO { cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32, pcwszFilePath: PCWSTR(path.as_ptr()), ..Default::default() };
        let mut d = WINTRUST_DATA {
            cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            fdwRevocationChecks: WTD_REVOKE_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut f },
            dwStateAction: WTD_STATEACTION_VERIFY,
            ..Default::default()
        };
        let mut how = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let ok = WinVerifyTrust(HWND(-1isize as *mut _), &mut how, &mut d as *mut _ as *mut _) == 0;
        let mut by = String::new();
        let data = WTHelperProvDataFromStateData(d.hWVTStateData);
        if ok && !data.is_null() {
            let signer = WTHelperGetProvSignerFromChain(data, 0, false, 0);
            if !signer.is_null() && (*signer).csCertChain > 0 {
                use windows::Win32::Security::Cryptography::*;
                let mut name = [0u16; 200];
                let n = CertGetNameStringW((*(*signer).pasCertChain).pCert, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, Some(&mut name));
                by = String::from_utf16_lossy(&name[..(n as usize).saturating_sub(1)]);
            }
        }
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND(-1isize as *mut _), &mut how, &mut d as *mut _ as *mut _);
        ok && by == "Microsoft Corporation"
    }
}

// ---- installing

pub struct Wish {
    pub dir: PathBuf,
    pub desktop: bool,
    /// Shortcuts the user removed stay removed.
    pub update: bool,
}

/// Renames, with patience for a virus scanner that still looks at the file.
fn shift(from: &Path, to: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(to.parent().unwrap())?;
    for i in 0.. {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(_) if i < 50 => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => bail!("{} is in use. Close the program that has it open and try again", from.display()),
        }
    }
    unreachable!()
}

fn files_in(dir: &Path, at: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let p = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            files_in(dir, &p, out);
        } else if let Ok(r) = p.strip_prefix(dir) {
            out.push(r.into());
        }
    }
}

/// Leftovers of an attempt that was cut off, for example by a power failure.
fn sweep(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(".setup-") {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Everything is laid out next to the old version first and then swapped in, so a failure leaves the old one as it was.
pub fn install(place: &Place, wish: &Wish, data: &[u8], step: &mut dyn FnMut(f32, &str) -> bool) -> anyhow::Result<()> {
    let dir = &wish.dir;
    ensure!(dir.is_absolute(), "Choose a folder with its full path.");
    let new_folder = !dir.exists();
    std::fs::create_dir_all(dir).with_context(|| format!("Can't write to {}. Choose another folder", dir.display()))?;
    sweep(dir);
    let stage = dir.join(format!(".setup-{}", std::process::id()));
    let (fresh, old) = (stage.join("new"), stage.join("old"));
    let give_up = || {
        let _ = std::fs::remove_dir_all(&stage);
        if new_folder {
            let _ = std::fs::remove_dir(dir);
        }
    };
    if !place.test && !has_webview() {
        step(0.02, "Getting Microsoft's WebView2, which draws the window");
        get_webview().inspect_err(|_| give_up())?;
    }
    let names = pack::unpack(data, &fresh, &mut |p, name| step(0.05 + p * 0.85, name)).inspect_err(|_| give_up())?;
    std::fs::write(fresh.join(LIST), names.join("\n"))?;

    step(0.92, "Putting everything in place");
    let mut tops: Vec<&str> = names.iter().map(|n| n.split('\\').next().unwrap()).chain([LIST]).collect();
    tops.sort_unstable();
    tops.dedup();
    let before: Option<Vec<String>> = std::fs::read_to_string(dir.join(LIST)).ok().map(|t| t.lines().map(str::to_lowercase).collect());
    let mut moved: Vec<(&str, bool)> = vec![];
    let swap = (|| {
        for t in &tops {
            let had = dir.join(t).exists();
            if had {
                shift(&dir.join(t), &old.join(t))?;
            }
            moved.push((t, had));
            shift(&fresh.join(t), &dir.join(t))?;
        }
        anyhow::Ok(())
    })();
    if let Err(e) = swap {
        for (t, had) in moved.iter().rev() {
            if dir.join(t).exists() {
                let _ = shift(&dir.join(t), &fresh.join(t));
            }
            if *had {
                let _ = shift(&old.join(t), &dir.join(t));
            }
        }
        give_up();
        return Err(e);
    }
    // Something the user put between Ghost's files stays. Without a list from last time, that is whatever isn't in the new version.
    let mut had = vec![];
    files_in(&old, &old, &mut had);
    for f in had {
        let ours = before.as_ref().is_some_and(|b| b.contains(&f.to_string_lossy().to_lowercase()));
        if !ours && !dir.join(&f).exists() && f.as_os_str() != LIST {
            let _ = shift(&old.join(&f), &dir.join(&f));
        }
    }
    let _ = std::fs::remove_dir_all(&stage);

    step(0.96, "Adding Ghost to the start menu");
    let app = dir.join(APP);
    if !wish.update || place.link().exists() {
        shortcut(&place.link(), &app).context("Ghost is installed, but the entry in the start menu couldn't be made")?;
    }
    if wish.desktop || (wish.update && place.desktop_link().exists()) {
        shortcut(&place.desktop_link(), &app)?;
    }
    let k = place.uninstall_key();
    let gone = dir.join("uninstall.exe");
    let mut all = vec![];
    files_in(dir, dir, &mut all);
    let size: u64 = all.iter().filter_map(|f| std::fs::metadata(dir.join(f)).ok()).map(|m| m.len()).sum();
    for (name, text) in [
        ("DisplayName", "Ghost".to_string()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").into()),
        ("DisplayIcon", format!("\"{}\"", app.display())),
        ("Publisher", "Gh0st2222".into()),
        ("InstallLocation", format!("\"{}\"", dir.display())),
        ("UninstallString", format!("\"{}\"", gone.display())),
        ("QuietUninstallString", format!("\"{}\" --quiet", gone.display())),
        ("URLInfoAbout", SITE.into()),
        ("MainBinaryName", APP.into()),
    ] {
        write(&k, name, &text)?;
    }
    write_number(&k, "NoModify", 1)?;
    write_number(&k, "NoRepair", 1)?;
    write_number(&k, "EstimatedSize", (size / 1024) as u32)?;
    // Where the installers up to 0.1.2 look for an earlier version.
    write(&place.own_key(), "", &dir.to_string_lossy())?;
    write(&place.id_key(), "DisplayName", "Ghost")?;
    write(&place.id_key(), "IconUri", &dir.join("ghost.png").to_string_lossy())?;
    step(1.0, "");
    Ok(())
}

// ---- removing

/// Takes off what the installer put there. `data` also moves sessions and settings to the recycle bin and deletes the saved keys.
pub fn remove(place: &Place, dir: &Path, data: bool, step: &mut dyn FnMut(f32, &str) -> bool) -> anyhow::Result<()> {
    let list = std::fs::read_to_string(dir.join(LIST)).ok().filter(|_| dir.join(APP).is_file()).with_context(|| format!("{} doesn't look like an installed Ghost, so nothing was removed", dir.display()))?;
    let names: Vec<&str> = list.lines().filter(|n| Path::new(n).components().all(|c| matches!(c, std::path::Component::Normal(_)))).collect();
    // The program first: if it can't go, everything else stays usable.
    let app = dir.join(APP);
    for i in 0.. {
        match std::fs::remove_file(&app) {
            Ok(()) => break,
            Err(_) if i < 50 => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => bail!("{} is in use. Close Ghost and try again", app.display()),
        }
    }
    let mut left = vec![];
    // Patience for a virus scanner that still looks at a file, but not for each of many files.
    let patient = std::time::Instant::now() + Duration::from_secs(10);
    let gone = |p: &Path| loop {
        match std::fs::remove_file(p) {
            Ok(()) => break true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break true,
            Err(_) if std::time::Instant::now() < patient => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => break false,
        }
    };
    for (i, n) in names.iter().enumerate() {
        step(i as f32 / names.len() as f32 * 0.8, n);
        let p = dir.join(n);
        if !gone(&p) {
            left.push(*n);
        }
        // Folders go as soon as they are empty.
        for up in p.ancestors().skip(1).take_while(|u| *u != dir && u.starts_with(dir)) {
            if std::fs::remove_dir(up).is_err() {
                break;
            }
        }
    }
    sweep(dir);
    let _ = std::fs::remove_file(dir.join(LIST));
    let _ = std::fs::remove_dir(dir);
    for l in [place.link(), place.desktop_link()] {
        if target(&l).is_some_and(|t| low(&t).starts_with(low(dir))) {
            let _ = std::fs::remove_file(l);
        }
    }
    for k in [place.uninstall_key(), place.own_key(), place.id_key()] {
        forget(&k);
    }
    if data {
        step(0.85, "Moving your sessions and settings to the recycle bin");
        recycle(&place.home)?;
        let web = place.local.join(ID);
        if web.is_dir() {
            let _ = std::fs::remove_dir_all(web);
        }
        if !place.test {
            forget_keys();
        }
    }
    step(1.0, "");
    ensure!(left.is_empty(), "Ghost is removed, but {} couldn't be deleted because another program uses it.", left.join(", "));
    Ok(())
}

fn recycle(dir: &Path) -> anyhow::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let from: Vec<u16> = dir.to_string_lossy().encode_utf16().chain([0, 0]).collect();
    // Windows asks first when something is too large for the recycle bin.
    let mut op = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING).0 as u16, ..Default::default() };
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 || op.fAnyOperationsAborted.as_bool() {
        bail!("Ghost is removed, but your sessions and settings are still in {}.", dir.display());
    }
    Ok(())
}

/// The keys of the connected services, from Windows Credential Manager.
fn forget_keys() {
    unsafe {
        let (mut n, mut list) = (0u32, std::ptr::null_mut());
        if CredEnumerateW(PCWSTR::null(), None, &mut n, &mut list).is_err() {
            return;
        }
        for c in std::slice::from_raw_parts(list, n as usize) {
            let name = (**c).TargetName;
            if name.to_string().is_ok_and(|s| s.ends_with(".Ghost Harness")) {
                let _ = CredDeleteW(PCWSTR(name.0), CRED_TYPE_GENERIC, None);
            }
        }
        CredFree(list as *const _);
    }
}

pub fn cancelled(e: &anyhow::Error) -> bool {
    e.is::<Cancelled>()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct T(tempfile::TempDir, Place);
    impl Drop for T {
        fn drop(&mut self) {
            forget(&self.1.keys);
        }
    }
    fn start() -> T {
        let t = tempfile::tempdir().unwrap();
        let p = Place::test(t.path());
        T(t, p)
    }
    /// A version of Ghost with these files.
    fn version(t: &T, files: &[(&str, &str)]) -> Vec<u8> {
        let src = t.0.path().join("src");
        let _ = std::fs::remove_dir_all(&src);
        std::fs::create_dir_all(&src).unwrap();
        let list: Vec<_> = files.iter().enumerate().map(|(i, (n, d))| { let p = src.join(i.to_string()); std::fs::write(&p, d).unwrap(); (n.to_string(), p) }).collect();
        pack::squeeze(&list).unwrap()
    }
    const ONE: &[(&str, &str)] = &[(APP, "one"), ("uninstall.exe", "u"), ("skills\\a\\SKILL.md", "a1"), ("skills\\gone\\SKILL.md", "g")];
    const TWO: &[(&str, &str)] = &[(APP, "two"), ("uninstall.exe", "u"), ("skills\\a\\SKILL.md", "a2"), ("skills\\b\\SKILL.md", "b")];
    fn yes(_: f32, _: &str) -> bool {
        true
    }
    fn text(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap_or_else(|_| "-".into())
    }

    #[test]
    fn installs_updates_and_removes() {
        let _com = Com::new();
        let t = start();
        let p = &t.1;
        let dir = p.usual();
        assert_eq!((dir.clone(), p.installed()), (p.local.join("Ghost"), None));
        install(p, &Wish { dir: dir.clone(), desktop: true, update: false }, &version(&t, ONE), &mut yes).unwrap();
        assert_eq!(p.installed(), Some((env!("CARGO_PKG_VERSION").into(), dir.clone())));
        assert_eq!(target(&p.link()).map(|t| low(&t)), Some(low(&dir.join(APP))));
        assert_eq!(target(&p.desktop_link()).map(|t| low(&t)), Some(low(&dir.join(APP))));

        // The user removed one shortcut and added a guide of their own.
        std::fs::remove_file(p.desktop_link()).unwrap();
        std::fs::write(dir.join("skills\\a\\mine.md"), "mine").unwrap();
        install(p, &Wish { dir: dir.clone(), desktop: false, update: true }, &version(&t, TWO), &mut yes).unwrap();
        assert_eq!((text(&dir.join(APP)), text(&dir.join("skills\\a\\SKILL.md")), text(&dir.join("skills\\b\\SKILL.md"))), ("two".into(), "a2".into(), "b".into()));
        assert!(!dir.join("skills\\gone").exists(), "what the new version no longer has is gone");
        assert_eq!(text(&dir.join("skills\\a\\mine.md")), "mine");
        assert!(p.link().exists() && !p.desktop_link().exists());
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert!(!names.iter().any(|n| n.to_string_lossy().starts_with(".setup")), "{names:?}");

        std::fs::write(p.home.join("settings.json"), "{}").unwrap();
        remove(p, &dir, false, &mut yes).unwrap();
        assert!(p.home.join("settings.json").exists(), "data stays unless asked");
        assert_eq!((p.installed(), p.link().exists()), (None, false));
        let mut rest = vec![];
        files_in(&dir, &dir, &mut rest);
        assert_eq!(rest, [PathBuf::from("skills\\a\\mine.md")], "only what the user added is left");
    }

    #[test]
    fn a_failure_leaves_the_old_version() {
        let _com = Com::new();
        let t = start();
        let p = &t.1;
        let dir = p.usual();
        install(p, &Wish { dir: dir.clone(), desktop: false, update: false }, &version(&t, ONE), &mut yes).unwrap();
        // A file that another program holds open, without letting anyone move it.
        use std::os::windows::fs::OpenOptionsExt;
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("skills\\a\\SKILL.md")).unwrap();
        let e = install(p, &Wish { dir: dir.clone(), desktop: false, update: true }, &version(&t, TWO), &mut yes).unwrap_err();
        assert!(format!("{e:#}").contains("in use"), "{e:#}");
        drop(held);
        assert_eq!((text(&dir.join(APP)), text(&dir.join("skills\\a\\SKILL.md")), text(&dir.join("skills\\gone\\SKILL.md"))), ("one".into(), "a1".into(), "g".into()));
        // Cancelled halfway, and a damaged file.
        let two = version(&t, TWO);
        assert!(cancelled(&install(p, &Wish { dir: dir.clone(), desktop: false, update: true }, &two, &mut |x, _| x < 0.3).unwrap_err()));
        assert!(install(p, &Wish { dir: dir.clone(), desktop: false, update: true }, &two[..two.len() / 2], &mut yes).is_err());
        assert_eq!(text(&dir.join(APP)), "one");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4);
        // Into a new folder, nothing of a failed attempt is left.
        let other = p.local.join("Other");
        assert!(install(p, &Wish { dir: other.clone(), desktop: false, update: false }, &two[..two.len() / 2], &mut yes).is_err());
        assert!(!other.exists());
    }

    #[test]
    fn takes_nothing_that_is_not_ghost() {
        let t = start();
        let d = t.0.path().join("Photos");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.jpg"), "x").unwrap();
        assert!(remove(&t.1, &d, false, &mut yes).is_err());
        assert!(d.join("a.jpg").exists());
        assert_eq!(fit(&d), d.join("Ghost"));
        assert_eq!(fit(&t.0.path().join("new")), t.0.path().join("new"));
    }

    #[test]
    fn sees_what_runs_from_a_folder() {
        let t = start();
        let exe = t.0.path().join("in\\waits.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::copy("C:\\Windows\\System32\\waitfor.exe", &exe).unwrap();
        let mut c = std::process::Command::new(&exe).args(["/T", "20", "GhostSetupTest"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let r = running(exe.parent().unwrap());
        let _ = c.kill();
        let _ = c.wait();
        assert_eq!(r.iter().map(|x| x.0).collect::<Vec<_>>(), [c.id()]);
        assert!(running(exe.parent().unwrap()).is_empty());
    }

    /// Downloads Microsoft's installer and checks its signature, but doesn't run it.
    #[test]
    #[ignore]
    fn webview_is_genuine() {
        let _com = Com::new();
        let f = fetch_webview().unwrap();
        std::fs::remove_file(f).unwrap();
        assert!(!signed(&std::env::current_exe().unwrap()));
    }
}
