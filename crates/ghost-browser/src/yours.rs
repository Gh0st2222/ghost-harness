//! Finds the browser the user really uses, and prepares a second copy of it for the agent.
//!
//! Browsers of the Firefox family keep their sign-ins readable for the user's own programs, so the copy starts with them.
//! Chrome and its relatives lock theirs to one profile. That lock is respected: the copy starts empty, and the user signs
//! in there once. Saved passwords are never copied.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    Chrome,
    Firefox,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub id: String,
    pub name: String,
    #[serde(skip)]
    pub exe: PathBuf,
    pub family: Family,
    /// The user's own profile. Only ever read.
    #[serde(skip)]
    pub from: PathBuf,
    /// When it was last used, and how much history it has.
    #[serde(skip)]
    pub used: Option<SystemTime>,
    #[serde(skip)]
    pub much: u64,
}

const ALL: &[(&str, &str, Family, &str, &str)] = &[
    ("firefox", "Firefox", Family::Firefox, "Mozilla Firefox\\firefox.exe", "Mozilla\\Firefox"),
    ("floorp", "Floorp", Family::Firefox, "Ablaze Floorp\\floorp.exe", "Floorp"),
    ("zen", "Zen", Family::Firefox, "Zen Browser\\zen.exe", "zen"),
    ("librewolf", "LibreWolf", Family::Firefox, "LibreWolf\\librewolf.exe", "librewolf"),
    ("waterfox", "Waterfox", Family::Firefox, "Waterfox\\waterfox.exe", "Waterfox"),
    ("edge", "Edge", Family::Chrome, "Microsoft\\Edge\\Application\\msedge.exe", "Microsoft\\Edge\\User Data"),
    ("chrome", "Chrome", Family::Chrome, "Google\\Chrome\\Application\\chrome.exe", "Google\\Chrome\\User Data"),
    ("brave", "Brave", Family::Chrome, "BraveSoftware\\Brave-Browser\\Application\\brave.exe", "BraveSoftware\\Brave-Browser\\User Data"),
    ("vivaldi", "Vivaldi", Family::Chrome, "Vivaldi\\Application\\vivaldi.exe", "Vivaldi\\User Data"),
    ("helium", "Helium", Family::Chrome, "imput\\Helium\\Application\\chrome.exe", "imput\\Helium\\User Data"),
    ("chromium", "Chromium", Family::Chrome, "Chromium\\Application\\chrome.exe", "Chromium\\User Data"),
];

/// The profile Firefox opens by itself: the one its installation names, or the one marked as default.
fn profile(root: &Path) -> Option<PathBuf> {
    let ini = std::fs::read_to_string(root.join("profiles.ini")).ok()?;
    let (mut part, mut own, mut marked, mut path) = (String::new(), None, None, String::new());
    for l in ini.lines().map(str::trim) {
        if let Some(p) = l.strip_prefix('[') {
            part = p.trim_end_matches(']').to_string();
            path.clear();
        } else if let Some((k, v)) = l.split_once('=') {
            match k {
                "Default" if part.starts_with("Install") => own = own.or(Some(v.to_string())),
                "Path" => path = v.to_string(),
                "Default" if part.starts_with("Profile") && v == "1" => marked = Some(path.clone()),
                _ => {}
            }
        }
    }
    [own, marked].into_iter().flatten().map(|p| root.join(p.replace('/', "\\"))).find(|p| p.join("cookies.sqlite").is_file())
}

/// Every browser on this computer that Ghost can drive.
pub fn all() -> Vec<Found> {
    let var = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let places: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].into_iter().filter_map(var).collect();
    let (roaming, local) = (var("APPDATA").unwrap_or_default(), var("LOCALAPPDATA").unwrap_or_default());
    // For tests: id|exe|profile.
    if let Some(t) = std::env::var_os("GHOST_YOUR_BROWSER") {
        let t = t.to_string_lossy().to_string();
        let p: Vec<&str> = t.split('|').collect();
        let Some((_, name, family, ..)) = ALL.iter().find(|a| a.0 == p[0]).filter(|_| p.len() == 3) else { return vec![] };
        return vec![Found { id: p[0].into(), name: name.to_string(), exe: p[1].into(), family: *family, from: p[2].into(), used: Some(SystemTime::now()), much: 1 }];
    }
    ALL.iter().filter_map(|(id, name, family, exe, data)| {
        let exe = places.iter().map(|p| p.join(exe)).find(|p| p.is_file())?;
        let (from, files) = match family {
            Family::Firefox => (profile(&roaming.join(data)).unwrap_or_default(), ["places.sqlite-wal", "places.sqlite"]),
            Family::Chrome => (local.join(data), ["Default\\History", "Default\\History-journal"]),
        };
        let seen: Vec<_> = files.iter().filter_map(|f| std::fs::metadata(from.join(f)).ok()).collect();
        let used = if from.as_os_str().is_empty() { None } else { seen.iter().filter_map(|m| m.modified().ok()).max() };
        Some(Found { id: id.to_string(), name: name.to_string(), exe, family: *family, from, used, much: seen.iter().map(|m| m.len()).sum() })
    }).collect()
}

/// The one the user uses: the newest, and of several used in the same days the one with more history. `before` is what was
/// chosen last time. It stays until it lies unused, because changing the browser means signing in again.
pub fn pick(all: &[Found], before: &str) -> Option<Found> {
    const DAY: u64 = 86_400;
    let newest = all.iter().filter_map(|b| b.used).max()?;
    let gap = |b: &Found| b.used.and_then(|u| newest.duration_since(u).ok()).unwrap_or(Duration::MAX);
    all.iter().find(|b| b.id == before && gap(b) < Duration::from_secs(14 * DAY)).or_else(|| all.iter().filter(|b| gap(b) < Duration::from_secs(2 * DAY)).max_by_key(|b| b.much)).cloned()
}

const PREFS: &str = r#"// Written by Ghost at each start.
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.startup.page", 0);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.sessionstore.resume_from_crash", false);
user_pref("toolkit.startup.max_resumed_crashes", -1);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);
user_pref("app.update.auto", false);
user_pref("app.update.checkInstallTime", false);
user_pref("signon.rememberSignons", false);
user_pref("identity.fxaccounts.enabled", false);
user_pref("media.volume_scale", "0.0");
user_pref("browser.download.useDownloadDir", false);
user_pref("browser.download.always_ask_before_handling_new_types", true);
user_pref("layout.css.devPixelsPerPx", "1.0");
"#;
/// What of the user's own preferences changes how pages look or whether they load.
const LOOKS: &[&str] = &["network.proxy.", "intl.accept_languages", "layout.css.prefers-color-scheme", "browser.theme.content-theme", "ui.systemUsesDarkTheme", "network.trr.", "security.enterprise_roots.enabled"];

/// Brings the copy of a Firefox profile up to date. The first time everything a sign-in needs is copied. Later only cookies
/// that are newer in the user's browser come along, so sign-ins made in the copy stay.
pub fn prepare(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let own = std::fs::read_to_string(from.join("prefs.js")).unwrap_or_default();
    let looks: String = own.lines().filter(|l| LOOKS.iter().any(|k| l.starts_with(&format!("user_pref(\"{k}")))).map(|l| format!("{l}\n")).collect();
    std::fs::write(to.join("user.js"), format!("{PREFS}{looks}"))?;
    if !from.join("cookies.sqlite").is_file() {
        return Ok(());
    }
    // Copied first, because the browser may be writing. What the copy holds is complete up to some moment.
    let fresh = to.join("fresh");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh)?;
    for f in ["cookies.sqlite", "cookies.sqlite-wal"] {
        if from.join(f).is_file() {
            std::fs::copy(from.join(f), fresh.join(f))?;
        }
    }
    if to.join("cookies.sqlite").is_file() {
        merge(&to.join("cookies.sqlite"), &fresh.join("cookies.sqlite"));
    } else {
        for f in ["cookies.sqlite-wal", "cookies.sqlite"] {
            if fresh.join(f).is_file() {
                std::fs::rename(fresh.join(f), to.join(f))?;
            }
        }
        for f in ["permissions.sqlite", "containers.json", "cert9.db", "SiteSecurityServiceState.bin"] {
            let _ = std::fs::copy(from.join(f), to.join(f));
        }
    }
    let _ = std::fs::remove_dir_all(&fresh);
    // Many sites keep their sign-in in the page's own storage. Sites the copy already knows keep theirs.
    for e in std::fs::read_dir(from.join("storage\\default")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let goal = to.join("storage\\default").join(&name);
        if name.starts_with("http") && !goal.exists() {
            for part in [".metadata-v2", "ls", "idb"] {
                let _ = site(&e.path().join(part), &goal.join(part));
            }
        }
    }
    Ok(())
}

/// A site's storage, unless it's so large that it holds more than a sign-in.
fn site(from: &Path, to: &Path) -> std::io::Result<()> {
    const MOST: u64 = 12 << 20;
    if from.is_file() {
        std::fs::create_dir_all(to.parent().unwrap_or(to))?;
        return std::fs::copy(from, to).map(|_| ());
    }
    let (mut files, mut todo, mut sum) = (vec![], vec![from.to_path_buf()], 0);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d)?.flatten() {
            let m = e.metadata()?;
            if m.is_dir() { todo.push(e.path()) } else if m.is_file() { (files.push(e.path()), sum += m.len()).1 }
        }
    }
    if sum > MOST {
        return Ok(());
    }
    for f in files {
        let goal = to.join(f.strip_prefix(from).unwrap_or(&f));
        std::fs::create_dir_all(goal.parent().unwrap_or(to))?;
        std::fs::copy(&f, &goal)?;
    }
    Ok(())
}

/// Takes over cookies that are newer. Windows brings the library for it. When the two differ in form, the copy stays as it is.
fn merge(into: &Path, fresh: &Path) -> bool {
    use std::ffi::{c_char, c_int, c_void, CString};
    #[link(name = "winsqlite3.dll", kind = "raw-dylib", modifiers = "+verbatim")]
    extern "C" {
        fn sqlite3_open_v2(name: *const c_char, db: *mut *mut c_void, flags: c_int, vfs: *const c_char) -> c_int;
        fn sqlite3_exec(db: *mut c_void, sql: *const c_char, each: *const c_void, arg: *mut c_void, error: *mut *mut c_char) -> c_int;
        fn sqlite3_busy_timeout(db: *mut c_void, ms: c_int) -> c_int;
        fn sqlite3_close_v2(db: *mut c_void) -> c_int;
    }
    const FIELDS: &str = "originAttributes,name,value,host,path,expiry,lastAccessed,creationTime,isSecure,isHttpOnly,inBrowserElement,sameSite,schemeMap";
    let sql = format!(
        "ATTACH '{}' AS f; INSERT OR REPLACE INTO main.moz_cookies({FIELDS}) SELECT {FIELDS} FROM f.moz_cookies n WHERE NOT EXISTS (SELECT 1 FROM main.moz_cookies o WHERE o.name=n.name AND o.host=n.host AND o.path=n.path AND o.originAttributes=n.originAttributes AND o.lastAccessed>=n.lastAccessed);",
        fresh.to_string_lossy().replace('\'', "''")
    );
    let (Ok(name), Ok(sql)) = (CString::new(into.to_string_lossy().as_bytes()), CString::new(sql)) else { return false };
    unsafe {
        let mut db = std::ptr::null_mut();
        let done = sqlite3_open_v2(name.as_ptr(), &mut db, 2, std::ptr::null()) == 0 && {
            sqlite3_busy_timeout(db, 2000);
            sqlite3_exec(db, sql.as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut()) == 0
        };
        sqlite3_close_v2(db);
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(id: &str, days: u64, much: u64) -> Found {
        Found { id: id.into(), name: id.into(), exe: PathBuf::new(), family: Family::Chrome, from: PathBuf::new(), used: Some(SystemTime::now() - Duration::from_secs(days * 86_400)), much }
    }

    #[test]
    fn picks_what_is_really_used() {
        let all = [b("firefox", 16, 30), b("floorp", 0, 10), b("chrome", 10, 37), b("helium", 7, 1)];
        assert_eq!(pick(&all, "").unwrap().id, "floorp");
        // Two in use: the one with more history, and no change from one day to the next.
        let all = [b("floorp", 1, 10), b("chrome", 0, 37)];
        assert_eq!(pick(&all, "").unwrap().id, "chrome");
        assert_eq!(pick(&all, "floorp").unwrap().id, "floorp");
        assert_eq!(pick(&[b("floorp", 20, 10), b("chrome", 0, 37)], "floorp").unwrap().id, "chrome");
        let mut none = b("edge", 0, 0);
        none.used = None;
        assert!(pick(&[none], "").is_none());
    }

    #[test]
    fn reads_which_profile_opens() {
        let t = std::env::temp_dir().join(format!("ghost-ini-{}", std::process::id()));
        for p in ["Profiles/a", "Profiles/b"] {
            std::fs::create_dir_all(t.join(p)).unwrap();
            std::fs::write(t.join(p).join("cookies.sqlite"), "").unwrap();
        }
        std::fs::write(t.join("profiles.ini"), "[Install1]\r\nDefault=Profiles/a\r\nLocked=1\r\n\r\n[Profile0]\r\nPath=Profiles/a\r\n[Profile1]\r\nPath=Profiles/b\r\nDefault=1\r\n").unwrap();
        assert!(profile(&t).unwrap().ends_with("Profiles\\a"));
        std::fs::write(t.join("profiles.ini"), "[Profile0]\nPath=Profiles/a\n[Profile1]\nPath=Profiles/b\nDefault=1\n").unwrap();
        assert!(profile(&t).unwrap().ends_with("Profiles\\b"));
        let _ = std::fs::remove_dir_all(t);
    }
}
