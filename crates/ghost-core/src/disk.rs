//! What takes the space in a project. Builds leave gigabytes behind that nobody looks at, because every tool keeps its old
//! output in case it helps again. This finds what can be made again, says how much it is, and clears it when asked.
//! Everything else, such as the disk of a virtual machine, is only shown.

use crate::util::{home, is_inside, run};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const GB: u64 = 1 << 30;
/// From here on leftovers are worth a word.
const MUCH: u64 = 10 * GB;
/// Less than this on a drive is little.
const LITTLE: u64 = 15 * GB;
/// Smaller leftovers are only counted together.
const SMALL: u64 = 50 << 20;
const LARGE: u64 = GB;
/// How long the compiler's notes on a part stay after their last use.
const STALE: Duration = Duration::from_secs(3 * 86_400);

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Item {
    pub path: String,
    /// What it is, in words.
    pub what: String,
    pub bytes: u64,
    /// Last change, in milliseconds.
    pub used: i64,
    /// Git keeps files of it, so it isn't just output.
    pub kept: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Report {
    pub path: String,
    /// Can be made again.
    pub leftovers: Vec<Item>,
    /// The sum of many little ones.
    pub small: u64,
    /// Single large files that are nobody's output as far as Ghost can tell.
    pub large: Vec<Item>,
}

impl Report {
    pub fn total(&self) -> u64 {
        self.leftovers.iter().filter(|i| !i.kept).map(|i| i.bytes).sum::<u64>() + self.small
    }
}

/// Goes by what lies in and beside a folder, because a name alone proves nothing.
fn kind(dir: &Path) -> Option<&'static str> {
    let name = dir.file_name()?.to_str()?.to_lowercase();
    let up = dir.parent()?;
    let beside = |names: &[&str]| names.iter().any(|n| up.join(n).is_file());
    Some(match name.as_str() {
        _ if dir.join(".rustc_info.json").is_file() && dir.join("CACHEDIR.TAG").is_file() => "Rust build output",
        "node_modules" if beside(&["package.json"]) => "Packages from npm",
        ".next" | ".nuxt" | ".turbo" | ".parcel-cache" | ".svelte-kit" if beside(&["package.json"]) => "Web build output",
        "__pycache__" | ".pytest_cache" | ".mypy_cache" | ".ruff_cache" => "Python cache",
        ".gradle" | "build" if beside(&["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"]) => "Gradle build output",
        "obj" if dir.join("project.assets.json").is_file() => ".NET build output",
        _ => return None,
    })
}

fn ms(t: std::io::Result<SystemTime>) -> i64 {
    t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}

/// Size and last change of everything in a folder. Links aren't followed.
fn measure(dir: &Path) -> (u64, i64) {
    let (mut sum, mut used, mut todo) = (0, 0, vec![dir.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                todo.push(e.path());
            } else if m.is_file() {
                sum += m.len();
                used = used.max(ms(m.modified()));
            }
        }
    }
    (sum, used)
}

pub fn size(path: &str) -> u64 {
    measure(Path::new(path)).0
}

/// Whether a session in this folder is about a project, and not about a drive or the whole user folder.
fn a_project(dir: &Path) -> bool {
    dir.parent().is_some() && dirs::home_dir().is_none_or(|h| !is_inside(&h, dir)) && !crate::util::on_network(&dir.to_string_lossy())
}

/// Looks through a project. Takes a second or two for a large one.
pub fn look(project: &Path) -> Report {
    let mut out = Report { path: project.to_string_lossy().into(), ..Default::default() };
    if !a_project(project) {
        return out;
    }
    let item = |p: &Path, what: &str, (bytes, used)| Item { path: p.to_string_lossy().into(), what: what.into(), bytes, used, kept: false };
    let (mut todo, mut found) = (vec![(project.to_path_buf(), 0)], vec![]);
    while let Some((d, deep)) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            let p = e.path();
            if m.is_dir() {
                if let Some(k) = kind(&p) {
                    found.push((p, k));
                } else if deep < 7 && e.file_name() != ".git" {
                    todo.push((p, deep + 1));
                }
            } else if m.is_file() && m.len() >= LARGE {
                out.large.push(item(&p, "", (m.len(), ms(m.modified()))));
            }
        }
    }
    // Most of the time goes into these, and a disk answers several questions at once.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let sizes = std::sync::Mutex::new(vec![(0, 0); found.len()]);
    std::thread::scope(|s| {
        for _ in 0..found.len().min(4) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((p, _)) = found.get(i) else { break };
                let r = measure(p);
                sizes.lock().unwrap()[i] = r;
            });
        }
    });
    for ((p, k), s) in found.iter().zip(sizes.into_inner().unwrap()) {
        if s.0 >= SMALL { out.leftovers.push(item(p, k, s)) } else { out.small += s.0 }
    }
    out.leftovers.sort_by_key(|i| std::cmp::Reverse(i.bytes));
    out.large.sort_by_key(|i| std::cmp::Reverse(i.bytes));
    out.large.truncate(12);
    out
}

/// Whether Git keeps anything in there. When Git can't tell, nothing is assumed to be safe.
async fn kept(dir: &Path) -> bool {
    let Some(up) = dir.parent() else { return true };
    match run("git", &["ls-files", "--cached", "--", &dir.to_string_lossy()], up, Duration::from_secs(20)).await {
        Ok(o) if o.status.success() => !o.stdout.is_empty(),
        Ok(o) => !String::from_utf8_lossy(&o.stderr).contains("not a git repository"),
        Err(_) => true,
    }
}

pub async fn report(project: PathBuf) -> Report {
    let mut r = tokio::task::spawn_blocking(move || look(&project)).await.unwrap_or_default();
    for i in &mut r.leftovers {
        i.kept = kept(Path::new(&i.path)).await;
    }
    r
}

/// Windows doesn't rename a folder while a program has something open in it. So this finds out whether a build runs.
fn unused(dir: &Path) -> bool {
    let mut other = dir.as_os_str().to_owned();
    other.push(format!(".{}", crate::util::id("try")));
    std::fs::rename(dir, &other).is_ok() && (0..50).any(|_| std::fs::rename(&other, dir).is_ok() || {
        std::thread::sleep(Duration::from_millis(100));
        false
    })
}

/// Deletes a folder that `look` found, after making sure again that it is one. Gives back how much it was.
pub async fn clear(dir: &Path, projects: &[String]) -> Result<u64, String> {
    let ours = projects.iter().map(Path::new).any(|p| a_project(p) && is_inside(dir, p) && !is_inside(p, dir));
    if !ours || kind(dir).is_none() {
        return Err("This isn’t a folder that can be made again.".into());
    }
    if kept(dir).await {
        return Err("Git keeps files of this folder, so Ghost leaves it alone.".into());
    }
    let dir = dir.to_path_buf();
    tokio::task::spawn_blocking(move || {
        if !unused(&dir) {
            return Err("A program is using this folder right now. Try again when it has ended.".to_string());
        }
        let (size, _) = measure(&dir);
        std::fs::remove_dir_all(&dir).map(|_| size).map_err(|e| format!("Not everything could be deleted: {e}. {} is still there.", said(measure(&dir).0)))
    }).await.map_err(|e| e.to_string())?
}

/// Clears what the Rust compiler noted about parts that haven't been built for days. It only saves time in the next build of
/// the same part, and one set stays behind for each version of it.
pub fn tidy(report: &Report) -> u64 {
    let old = |p: &Path| {
        let inner = std::fs::read_dir(p).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()?.modified().ok());
        inner.chain(std::fs::metadata(p).and_then(|m| m.modified())).max().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > STALE)
    };
    let dirs = |p: &Path| std::fs::read_dir(p).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect::<Vec<_>>();
    let mut freed = 0;
    for i in report.leftovers.iter().filter(|i| !i.kept && kind(Path::new(&i.path)) == Some("Rust build output")) {
        // target/debug, and target/<system>/debug for other systems.
        let first = dirs(Path::new(&i.path));
        let second = first.iter().flat_map(|d| dirs(d)).collect::<Vec<_>>();
        for part in first.iter().chain(&second).map(|d| d.join("incremental")).filter(|d| d.is_dir()).flat_map(|d| dirs(&d)) {
            if old(&part) && unused(&part) {
                let size = measure(&part).0;
                freed += if std::fs::remove_dir_all(&part).is_ok() { size } else { 0 };
            }
        }
    }
    freed
}

/// Free and total bytes of the drive a folder is on.
pub fn room(dir: &Path) -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        use windows::{core::HSTRING, Win32::Storage::FileSystem::GetDiskFreeSpaceExW};
        let (mut free, mut total) = (0, 0);
        unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir.as_os_str()), Some(&mut free), Some(&mut total), None) }.ok()?;
        Some((free, total))
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        None
    }
}

pub fn said(bytes: u64) -> String {
    if bytes >= GB { format!("{:.1} GB", bytes as f64 / GB as f64) } else { format!("{} MB", bytes >> 20) }
}

/// A word to the agent when it's worth one: much lies around, or the drive is nearly full. `told` is what it heard last time.
pub fn word(r: &Report, room: Option<(u64, u64)>, told: u64) -> Option<String> {
    let total = r.total();
    let tight = room.is_some_and(|(free, _)| free < LITTLE);
    if !(total >= MUCH || tight && total >= GB) || total < told * 2 {
        return None;
    }
    let names: Vec<String> = r.leftovers.iter().filter(|i| !i.kept).take(4).map(|i| format!("{} {}", crate::util::show(Path::new(&i.path), Path::new(&r.path)), said(i.bytes))).collect();
    let free = room.map(|(f, _)| format!(", and the drive has {} left", said(f))).unwrap_or_default();
    Some(format!("build output in this project takes {} now ({}){free}. All of that can be made again. When no build is running and it suits your work, clear what you don't need any more, such as old targets or profiles. Leave alone what you didn't make, above all disks of virtual machines.", said(total), names.join(", ")))
}

// ---- Ghost's own folder

#[derive(Serialize, Clone, Debug)]
pub struct Own {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub bytes: u64,
    /// Can be cleared from the settings.
    pub clear: bool,
}

const CACHES: &[&str] = &["component_crx_cache", "GPUPersistentCache", "GrShaderCache", "GraphiteDawnCache", "ShaderCache", "Default/Cache", "Default/Code Cache", "Default/GPUCache", "Default/DawnGraphiteCache", "Default/DawnWebGPUCache", "cache2", "startupCache", "shader-cache"];

fn caches() -> Vec<PathBuf> {
    let all = std::fs::read_dir(home()).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("browser"));
    all.flat_map(|e| CACHES.iter().map(move |c| e.path().join(c))).filter(|p| p.is_dir()).collect()
}

pub fn own() -> Vec<Own> {
    let size = |n: &str| measure(&home().join(n)).0;
    let cache: u64 = caches().iter().map(|p| measure(p).0).sum();
    let browsers: u64 = std::fs::read_dir(home()).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("browser")).map(|e| measure(&e.path()).0).sum();
    vec![
        Own { id: "chats", name: "Chats", about: "With their pictures. Deleting a session in the list frees its part", bytes: size("sessions"), clear: false },
        Own { id: "undo", name: "Undo data", about: "Cleared by itself when a session wasn’t used for the days you chose", bytes: size("shadow"), clear: false },
        Own { id: "cache", name: "Browser cache", about: "Pages load again when they’re needed. Sign-ins stay", bytes: cache, clear: true },
        Own { id: "browser", name: "Ghost’s browser", about: "Its sign-ins, pages’ data and parts of the browser itself", bytes: browsers.saturating_sub(cache), clear: false },
    ]
}

pub fn clear_cache() -> Result<u64, String> {
    let mut freed = 0;
    for p in caches() {
        if !unused(&p) {
            return Err("Ghost’s browser is open. Try again when no session uses it.".into());
        }
        let size = measure(&p).0;
        std::fs::remove_dir_all(&p).map_err(|e| format!("Not everything could be deleted: {e}"))?;
        freed += size;
    }
    Ok(freed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(p: &Path, n: usize) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, vec![1u8; n]).unwrap();
    }
    fn target(t: &Path) {
        put(&t.join(".rustc_info.json"), 2);
        put(&t.join("CACHEDIR.TAG"), 2);
    }

    #[tokio::test]
    async fn clears_only_what_can_be_made_again() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path();
        target(&p.join("target"));
        put(&p.join("target/debug/a.exe"), 60 << 20);
        put(&p.join("node_modules/x/i.js"), 10);
        put(&p.join("web/package.json"), 2);
        put(&p.join("web/node_modules/x/i.js"), 1000);
        // Named like one, but somebody's own.
        put(&p.join("plans/target/plan.md"), 10);
        put(&p.join("plans/build/plan.md"), 10);
        let r = look(p);
        assert_eq!(r.leftovers.len(), 1, "{r:?}");
        assert!(r.leftovers[0].what == "Rust build output" && r.small == 1000 && r.large.is_empty());
        let all = vec![p.to_string_lossy().to_string()];
        for no in ["plans/target", "plans/build", "node_modules", "plans", ""] {
            assert!(clear(&p.join(no), &all).await.is_err(), "{no}");
        }
        assert!(clear(&p.join("target"), &["C:\\another".into()]).await.is_err());
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let open = std::fs::OpenOptions::new().read(true).share_mode(7).open(p.join("target/debug/a.exe")).unwrap();
            assert!(clear(&p.join("target"), &all).await.unwrap_err().contains("using this folder"));
            drop(open);
        }
        assert!(p.join("target/debug/a.exe").exists());
        assert!(clear(&p.join("target"), &all).await.unwrap() > 60 << 20);
        assert!(!p.join("target").exists() && p.join("plans/target/plan.md").exists());
        assert_eq!(std::fs::read_dir(p).unwrap().count(), 3);
    }

    #[tokio::test]
    async fn what_git_keeps_stays() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path();
        put(&p.join("package.json"), 2);
        put(&p.join("node_modules/x/i.js"), 10);
        for a in [&["init", "-q"][..], &["add", "-A"]] {
            assert!(run("git", a, p, Duration::from_secs(20)).await.unwrap().status.success());
        }
        assert!(clear(&p.join("node_modules"), &[p.to_string_lossy().into()]).await.unwrap_err().contains("Git keeps"));
    }

    #[test]
    fn old_notes_of_the_compiler_go_and_fresh_ones_stay() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path();
        target(&p.join("target"));
        put(&p.join("target/debug/a"), 51 << 20);
        put(&p.join("target/debug/incremental/old-1/x"), 1000);
        put(&p.join("target/debug/incremental/new-1/x"), 1000);
        put(&p.join("target/x86_64-pc-windows-msvc/release/incremental/old-2/x"), 1000);
        let then = SystemTime::now() - STALE * 2;
        for d in ["target/debug/incremental/old-1", "target/x86_64-pc-windows-msvc/release/incremental/old-2"] {
            for f in [p.join(d).join("x"), p.join(d)] {
                #[cfg(windows)]
                let o = { use std::os::windows::fs::OpenOptionsExt; std::fs::OpenOptions::new().write(true).custom_flags(0x0200_0000).open(&f).unwrap() };
                #[cfg(not(windows))]
                let o = std::fs::File::open(&f).unwrap();
                o.set_modified(then).unwrap();
            }
        }
        assert_eq!(tidy(&look(p)), 2000);
        assert!(p.join("target/debug/incremental/new-1/x").exists() && p.join("target/debug/a").exists());
    }

    #[test]
    fn a_word_only_when_it_is_worth_one() {
        let item = |b| Item { path: "C:\\p\\target".into(), what: String::new(), bytes: b, used: 0, kept: false };
        let r = |b| Report { path: "C:\\p".into(), leftovers: vec![item(b)], ..Default::default() };
        let wide = Some((200 * GB, 400 * GB));
        assert!(word(&r(9 * GB), wide, 0).is_none());
        assert!(word(&r(12 * GB), wide, 0).unwrap().contains("12.0 GB"));
        assert!(word(&r(15 * GB), wide, 12 * GB).is_none() && word(&r(25 * GB), wide, 12 * GB).is_some());
        assert!(word(&r(2 * GB), Some((5 * GB, 400 * GB)), 0).unwrap().contains("5.0 GB left"));
        #[cfg(windows)]
        assert!(room(Path::new("C:\\")).is_some_and(|(f, t)| f > 0 && t > f));
        assert!(!a_project(Path::new("C:\\")) && !a_project(&dirs::home_dir().unwrap()));
    }
}
