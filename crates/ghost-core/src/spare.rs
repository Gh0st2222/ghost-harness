//! A second copy of projects, chats and notes in a folder the user chose, best on another drive.
//! It only ever reads the originals. Files arrive as ordinary files, and the history as a Git repository that can be cloned.

use crate::checkpoint::SKIP;
use crate::util::{home, is_inside, now_ms, NO_WINDOW};
use anyhow::{bail, ensure, Context};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const NAME: &str = "Ghost copy";
/// Says which installation of Ghost the copy is from, and when it was last brought up to date.
const MARK: &str = "ghost-copy.json";
const README: &str = "How to get things back.txt";
/// Only on the way. A copy that was cut off never takes the place of a whole one.
const PART: &str = ".ghost-part";

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Mark {
    id: String,
    at: i64,
}

/// How things stand, for the interface.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct State {
    pub busy: bool,
    /// When everything was last copied, or 0.
    pub at: i64,
    pub error: String,
    /// Where the copy is.
    pub place: String,
    /// What lies on the same disk as the copy, so it doesn't help when that disk breaks. An empty name means the chats and notes.
    pub same_disk: Vec<String>,
}

fn mark(root: &Path) -> Option<Mark> {
    serde_json::from_slice(&std::fs::read(root.join(MARK)).ok()?).ok()
}

/// The copy of this installation in the chosen folder. A new Ghost after a broken disk must never write over the old copy, so it gets its own.
fn root(folder: &Path, id: &str) -> Option<PathBuf> {
    (1..100).map(|n| folder.join(if n == 1 { NAME.into() } else { format!("{NAME} {n}") })).find(|r| !r.exists() || mark(r).is_some_and(|m| m.id == id))
}

pub fn state(folder: &str, id: &str, projects: &[String]) -> State {
    if folder.is_empty() {
        return State::default();
    }
    let folder = Path::new(folder);
    let at = root(folder, id).filter(|r| r.exists());
    let near = |p: &&String| p.is_empty() && same_disk(folder, &home()) || !p.is_empty() && same_disk(folder, Path::new(p.as_str()));
    let own = String::new();
    let same_disk = std::iter::once(&own).chain(projects).filter(near).map(|p| Path::new(p).file_name().map(|n| n.to_string_lossy().into()).unwrap_or_default()).collect();
    State { at: at.as_ref().and_then(|r| mark(r)).map_or(0, |m| m.at), place: at.map(|r| r.to_string_lossy().into()).unwrap_or_default(), same_disk, ..Default::default() }
}

/// Whether this folder is such a copy.
pub fn is_copy(p: &Path) -> bool {
    mark(p).is_some_and(|m| !m.id.is_empty())
}

/// Whether a folder can hold the copy at all.
pub fn fits(folder: &Path) -> anyhow::Result<()> {
    ensure!(folder.is_dir(), "{} isn’t there. Is the drive connected?", folder.display());
    ensure!(!is_inside(folder, &home()), "This folder belongs to Ghost itself. Choose one outside of it.");
    Ok(())
}

/// What is copied in one go.
pub struct Job {
    pub folder: PathBuf,
    pub id: String,
    pub projects: Vec<PathBuf>,
}

/// Copies all of it. Trouble with one part doesn't keep the others from being copied, and is named at the end.
pub fn copy(job: &Job) -> anyhow::Result<()> {
    fits(&job.folder)?;
    let root = root(&job.folder, &job.id).context("There are too many copies in this folder already.")?;
    std::fs::create_dir_all(&root).with_context(|| format!("{} can’t be written to", job.folder.display()))?;
    // First of all, so that what follows is known to be ours.
    let at = mark(&root).map_or(0, |m| m.at);
    crate::config::write_atomic(&root.join(MARK), &serde_json::to_vec(&Mark { id: job.id.clone(), at })?)?;
    std::fs::write(root.join(README), readme())?;
    let mut trouble = vec![];
    for p in &job.projects {
        if let Err(e) = project(p, &root) {
            trouble.push(format!("{}: {e:#}", p.file_name().map_or_else(|| p.to_string_lossy(), |n| n.to_string_lossy())));
        }
    }
    if let Err(e) = own(&root) {
        trouble.push(format!("chats and notes: {e:#}"));
    }
    ensure!(trouble.is_empty(), "{}", trouble.join(". "));
    crate::config::write_atomic(&root.join(MARK), &serde_json::to_vec(&Mark { id: job.id.clone(), at: now_ms() })?)?;
    Ok(())
}

/// A deleted chat shouldn't live on in the copy.
pub fn forget(folder: &str, id: &str, session: &str) {
    if folder.is_empty() || !session.starts_with("ses_") {
        return;
    }
    if let Some(r) = root(Path::new(folder), id).filter(|r| r.exists()) {
        let _ = std::fs::remove_dir_all(r.join("chats").join(session));
    }
}

/// Chats, notes, and the guides and prompts the user wrote for Ghost.
fn own(root: &Path) -> anyhow::Result<()> {
    let home = home();
    tree(&home.join("sessions"), &root.join("chats"), false)?;
    for name in ["memory.md", "AGENTS.md"] {
        if home.join(name).is_file() {
            file(&home.join(name), &root.join("notes").join(name))?;
        }
    }
    for name in ["memory", "skills", "commands"] {
        tree(&home.join(name), &root.join("notes").join(name), false)?;
    }
    Ok(())
}

/// "RustOS 1f3a" for C:\Projects\RustOS, so two projects of the same name don't mix.
fn folder_name(project: &Path) -> String {
    let hash = crate::checkpoint::folder(project).file_name().map(|n| n.to_string_lossy()[..6].to_string()).unwrap_or_default();
    format!("{} {hash}", project.file_name().map_or("project".into(), |n| n.to_string_lossy()))
}

/// A chat can also be about a whole drive or the user's own folder. That's no project, and far too much.
pub fn is_project(p: &Path) -> bool {
    p.is_dir() && p.parent().is_some() && !is_inside(&dirs::home_dir().unwrap_or_default(), p)
}

fn project(from: &Path, root: &Path) -> anyhow::Result<()> {
    ensure!(from.is_dir(), "the folder is gone");
    ensure!(!is_inside(root, from), "the copy can’t lie inside the project itself");
    let to = root.join("projects").join(folder_name(from));
    std::fs::create_dir_all(&to)?;
    // The history first: it's what was committed on purpose, and it's quick.
    let history = history(from, &to.join("history.git"));
    tree(from, &to.join("files"), true)?;
    history.context("its Git history")
}

/// Brings one folder into the state of another. With `skip`, what Git ignores and what can be made again is left out.
fn tree(from: &Path, to: &Path, skip: bool) -> anyhow::Result<()> {
    if !from.is_dir() {
        return Ok(());
    }
    let mut leave = ignore::gitignore::GitignoreBuilder::new(from);
    for l in SKIP.lines().filter(|_| skip) {
        leave.add_line(None, l)?;
    }
    let leave = leave.build()?;
    let walk = ignore::WalkBuilder::new(from)
        .standard_filters(false)
        .git_ignore(skip)
        .git_exclude(skip)
        .parents(skip)
        .require_git(false)
        .filter_entry(move |e| !leave.matched(e.path(), e.file_type().is_some_and(|t| t.is_dir())).is_ignore())
        .build();
    let (mut here, mut trouble) = (HashSet::new(), None);
    for e in walk {
        // A file that vanished or can't be read is named, and the rest still copied.
        let e = match e {
            Ok(e) => e,
            Err(e) => {
                trouble.get_or_insert(e.to_string());
                continue;
            }
        };
        // Links lead elsewhere, and aren't followed.
        if !e.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let Ok(rel) = e.path().strip_prefix(from) else { continue };
        here.insert(rel.to_path_buf());
        if let Err(e) = file(e.path(), &to.join(rel)) {
            if full(&e) {
                bail!("the drive is full");
            }
            if e.kind() != std::io::ErrorKind::NotFound || from.join(rel).exists() {
                trouble.get_or_insert(format!("{}: {e}", rel.display()));
            }
        }
    }
    // Chats go only when the user deletes one, so nothing is removed for them here.
    if skip && !here.is_empty() && trouble.is_none() {
        clear(to, to, &here);
    }
    match trouble {
        Some(t) => bail!("{t}"),
        None => Ok(()),
    }
}

fn full(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(39 | 112))
}

/// Removes files from the copy that the project no longer has. True when the folder is empty afterwards.
fn clear(root: &Path, dir: &Path, here: &HashSet<PathBuf>) -> bool {
    let mut empty = true;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let gone = if e.file_type().is_ok_and(|t| t.is_dir()) {
            clear(root, &p, here) && std::fs::remove_dir(&p).is_ok()
        } else {
            p.strip_prefix(root).is_ok_and(|r| !here.contains(r)) && remove(&p).is_ok()
        };
        empty &= gone;
    }
    empty
}

fn remove(p: &Path) -> std::io::Result<()> {
    std::fs::remove_file(p).or_else(|_| {
        writable(p)?;
        std::fs::remove_file(p)
    })
}

#[allow(clippy::permissions_set_readonly_false)]
fn writable(p: &Path) -> std::io::Result<()> {
    let mut m = p.metadata()?.permissions();
    m.set_readonly(false);
    std::fs::set_permissions(p, m)
}

/// Copies a file unless the copy has the same size and time.
fn file(from: &Path, to: &Path) -> std::io::Result<()> {
    let a = from.metadata()?;
    if let Ok(b) = to.metadata() {
        // Some drives only keep every second second.
        let apart = |x: std::time::SystemTime, y: std::time::SystemTime| x.duration_since(y).or_else(|_| y.duration_since(x)).unwrap_or_default().as_secs();
        if a.len() == b.len() && a.modified().ok().zip(b.modified().ok()).is_some_and(|(x, y)| apart(x, y) < 2) {
            return Ok(());
        }
        // A chat only grows, and a long one is too large to be copied whole after every commit.
        if from.extension().is_some_and(|e| e == "jsonl") && b.len() < a.len() && grown(from, to, b.len())? {
            return Ok(());
        }
    }
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut part = to.as_os_str().to_owned();
    part.push(PART);
    let part = PathBuf::from(part);
    let done = std::fs::copy(from, &part).and_then(|_| {
        std::fs::rename(&part, to).or_else(|_| {
            writable(to)?;
            std::fs::rename(&part, to)
        })
    });
    if done.is_err() {
        let _ = remove(&part);
    }
    done
}

/// Adds what is new at the end. False when the copy isn't simply the beginning of the file.
fn grown(from: &Path, to: &Path, have: u64) -> std::io::Result<bool> {
    use std::io::{Read, Seek, SeekFrom};
    let mut a = std::fs::File::open(from)?;
    let Ok(mut b) = std::fs::OpenOptions::new().read(true).append(true).open(to) else { return Ok(false) };
    let back = have.min(4096);
    let (mut x, mut y) = (vec![0; back as usize], vec![0; back as usize]);
    a.seek(SeekFrom::Start(have - back))?;
    b.seek(SeekFrom::Start(have - back))?;
    a.read_exact(&mut x)?;
    b.read_exact(&mut y)?;
    if x != y {
        return Ok(false);
    }
    let time = from.metadata()?.modified()?;
    std::io::copy(&mut a, &mut b)?;
    b.set_modified(time)?;
    Ok(true)
}

fn git(dir: &Path, args: &[&str]) -> anyhow::Result<String> {
    let mut cmd = Command::new("git");
    // A drive without owners, such as a USB stick, would otherwise be refused.
    cmd.args(["-c", "core.longpaths=true", "-c", "safe.directory=*", "-c", "gc.autoDetach=false"]).args(args).current_dir(dir);
    cmd.env("GIT_TERMINAL_PROMPT", "0").env("LC_ALL", "C").env_remove("GHOST_API_KEY").stdin(std::process::Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, NO_WINDOW);
    let out = cmd.output()?;
    ensure!(out.status.success(), "{}", crate::util::clip(String::from_utf8_lossy(&out.stderr).trim(), 300));
    Ok(String::from_utf8_lossy(&out.stdout).trim().into())
}

/// All branches and tags of the project's repository. It's fetched from there, so nothing is written into the original.
fn history(project: &Path, to: &Path) -> anyhow::Result<()> {
    // Without Git, a repository or a commit there is no history.
    let Ok(top) = git(project, &["rev-parse", "--show-toplevel"]) else { return Ok(()) };
    let Ok(head) = git(project, &["rev-parse", "--verify", "-q", "HEAD"]) else { return Ok(()) };
    if !to.join("HEAD").exists() {
        std::fs::create_dir_all(to)?;
        git(to, &["init", "-q", "--bare", "--template=", "."])?;
        // What a rewritten branch had before can still be found.
        git(to, &["config", "core.logAllRefUpdates", "always"])?;
    }
    git(to, &["--git-dir=.", "fetch", "-q", "--no-tags", "--update-shallow", "--recurse-submodules=no", &top, "+refs/heads/*:refs/heads/*", "+refs/tags/*:refs/tags/*", "+HEAD:refs/ghost/head"])?;
    if let Ok(branch) = git(project, &["symbolic-ref", "-q", "HEAD"]) {
        git(to, &["--git-dir=.", "symbolic-ref", "HEAD", &branch])?;
    }
    // The project may have a newer commit by now, but this one has to be here.
    git(to, &["--git-dir=.", "cat-file", "-e", &format!("{head}^{{commit}}")]).map(|_| ())
}

fn readme() -> String {
    "This folder is a second copy that Ghost makes of your work. Ghost only writes here and never reads it back by itself.\r\n\r\n\
projects\\<name>\\files        Your project as ordinary files. Copy the folder to where you want it.\r\n\
projects\\<name>\\history.git  Its Git history with all branches. To get it back, run:\r\n\
                             git clone \"<this folder>\\projects\\<name>\\history.git\" MyProject\r\n\
chats                        Your sessions with Ghost. Close Ghost, then copy what is in here to\r\n\
                             %USERPROFILE%\\.ghost\\sessions\r\n\
notes                        What Ghost noted about you and your projects, and your own guides. Copy it to\r\n\
                             %USERPROFILE%\\.ghost\r\n\r\n\
Not in here: files that Git ignores, such as .env files, folders that can be made again, such as node_modules or target,\r\n\
very large kinds of files, such as videos and disk images, and your keys and settings.\r\n"
        .into()
}

/// Whether two places are on the same physical disk. C and D often are. When Windows won't say, the drive letter decides.
#[cfg(windows)]
pub fn same_disk(a: &Path, b: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows::core::HSTRING;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows::Win32::System::Ioctl::{IOCTL_STORAGE_GET_DEVICE_NUMBER, STORAGE_DEVICE_NUMBER};
    use windows::Win32::System::IO::DeviceIoControl;
    let letter = |p: &Path| match p.components().next() {
        Some(Component::Prefix(x)) => match x.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => Some(d.to_ascii_uppercase() as char),
            _ => None,
        },
        _ => None,
    };
    let disk = |l: char| unsafe {
        let h = CreateFileW(&HSTRING::from(format!("\\\\.\\{l}:")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
        let mut n = STORAGE_DEVICE_NUMBER::default();
        let ok = DeviceIoControl(h, IOCTL_STORAGE_GET_DEVICE_NUMBER, None, 0, Some(&mut n as *mut _ as *mut _), std::mem::size_of_val(&n) as u32, Some(&mut 0), None);
        let _ = CloseHandle(h);
        ok.ok().map(|_| (n.DeviceType, n.DeviceNumber))
    };
    let (Some(a), Some(b)) = (letter(a), letter(b)) else { return false };
    a == b || disk(a).zip(disk(b)).is_some_and(|(x, y)| x == y)
}

#[cfg(not(windows))]
pub fn same_disk(_: &Path, _: &Path) -> bool {
    false
}
