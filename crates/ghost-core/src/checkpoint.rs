//! Undo for everything the agent does to a project, including what its commands change.
//! A separate git repository outside the project records each state. The project's own repository is never touched.

use crate::history::FileStat;
use crate::util::{home, is_inside};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

pub struct Shadow {
    git: PathBuf,
    work: PathBuf,
    lock: tokio::sync::Mutex<()>,
    /// How often a snapshot took too long. After two, the project counts as too large until Ghost restarts.
    slow: AtomicU8,
    /// Differences between two states never change, so they are worked out once.
    known: Mutex<HashMap<(String, String), Arc<Differences>>>,
}

/// One file that differs: its mode and content id before and after.
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    pub mode: String,
    pub blob: String,
    pub blob_after: String,
}
pub type Differences = BTreeMap<String, Side>;

/// What came of putting files back.
#[derive(serde::Serialize, Default, Debug)]
pub struct Restored {
    pub done: Vec<String>,
    /// Changed again after the user looked at them, so they were left alone.
    pub kept: Vec<String>,
}

const TOO_LARGE: &str = "the project is too large to record quickly";
const LIMIT: Duration = Duration::from_secs(45);

pub(crate) const SKIP: &str = "node_modules/\ntarget/\ndist/\nbuild/\n.next/\n.nuxt/\n.venv/\nvenv/\n__pycache__/\n.git/\n.gradle/\n.cache/\n.turbo/\nbin/Debug/\nbin/Release/\nobj/\n*.iso\n*.mp4\n*.mov\n*.mkv\n*.zip\n*.7z\n*.rar\n*.gguf\n*.safetensors\n*.vhdx\n";

/// Where the snapshots of a project are kept.
pub fn folder(project: &Path) -> PathBuf {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for b in project.to_string_lossy().to_lowercase().bytes() {
        hash = (hash ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    home().join("shadow").join(format!("{hash:016x}"))
}

const DAY: Duration = Duration::from_secs(20 * 3600);

/// Keeps the given states of one store and lets git delete the rest. None means no session uses the store at all.
///
/// What was written in the last day always stays, so a turn that is just starting can't lose its snapshot.
pub async fn clean(dir: &Path, keep: Option<&[String]>) {
    let age = |f: &str| std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    if !dir.join("HEAD").is_file() || age("cleaned").is_some_and(|a| a < DAY) {
        return;
    }
    let Some(keep) = keep else {
        if age("index").or(age("HEAD")).is_some_and(|a| a > DAY) {
            let _ = std::fs::remove_dir_all(dir);
        }
        return;
    };
    let s = Shadow::at(dir.into(), dir.into());
    let gone = s.missing(keep).await;
    let want: HashSet<&str> = keep.iter().map(String::as_str).filter(|t| !gone.contains(*t)).collect();
    let Ok(have) = s.git(&["for-each-ref", "--format=%(refname:lstrip=2)", "refs/ghost"]).await else { return };
    let have: HashSet<&str> = have.lines().collect();
    let mut orders: String = want.difference(&have).map(|t| format!("create refs/ghost/{t} {t}\n")).collect();
    orders.extend(have.difference(&want).map(|t| format!("delete refs/ghost/{t}\n")));
    if !orders.is_empty() && s.git_with(&["update-ref", "--stdin"], Some(orders), None, LIMIT).await.is_err() {
        return;
    }
    if s.git_with(&["-c", "pack.threads=2", "gc", "--quiet", "--prune=1.day.ago"], None, None, Duration::from_secs(900)).await.is_ok() {
        let _ = std::fs::write(dir.join("cleaned"), "");
    }
}

impl Shadow {
    /// The error says why there can't be snapshots here.
    pub fn new(project: &Path) -> Result<Self, String> {
        let user = dirs::home_dir().unwrap_or_default();
        if project.parent().is_none() {
            return Err("Ghost doesn’t record a whole drive".into());
        }
        if is_inside(&user, project) {
            return Err("Ghost doesn’t record your whole user folder".into());
        }
        if !project.is_dir() {
            return Err("the project folder is gone".into());
        }
        Ok(Self::at(folder(project), project.into()))
    }

    pub fn at(git: PathBuf, work: PathBuf) -> Self {
        Self { git, work, lock: Default::default(), slow: Default::default(), known: Default::default() }
    }

    async fn git(&self, args: &[&str]) -> anyhow::Result<String> {
        self.git_with(args, None, None, LIMIT).await
    }

    async fn git_with(&self, args: &[&str], input: Option<String>, index: Option<&Path>, limit: Duration) -> anyhow::Result<String> {
        let mut cmd = tokio::process::Command::new("git");
        cmd.arg(format!("--git-dir={}", self.git.display())).arg(format!("--work-tree={}", self.work.display()));
        for o in ["core.autocrlf=false", "core.safecrlf=false", "core.longpaths=true", "core.quotepath=false", "gc.auto=0", "advice.addEmbeddedRepo=false"] {
            cmd.args(["-c", o]);
        }
        cmd.args(args).current_dir(if self.work.is_dir() { &self.work } else { &self.git });
        cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
        if let Some(i) = index {
            cmd.env("GIT_INDEX_FILE", i);
        }
        #[cfg(windows)]
        cmd.creation_flags(crate::util::NO_WINDOW);
        let work = async {
            let mut child = cmd.spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { anyhow::anyhow!("Git isn’t installed") } else { e.into() })?;
            let feed = child.stdin.take().zip(input).map(|(mut pipe, text)| tokio::spawn(async move { pipe.write_all(text.as_bytes()).await }));
            let out = child.wait_with_output().await?;
            if let Some(f) = feed {
                let _ = f.await;
            }
            anyhow::Ok(out)
        };
        let out = tokio::time::timeout(limit, work).await.map_err(|_| anyhow::anyhow!(TOO_LARGE))??;
        if !out.status.success() {
            anyhow::bail!("{}", crate::util::clip(String::from_utf8_lossy(&out.stderr).trim(), 400));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Records the project as it is now and returns a name for that state.
    pub async fn take(&self) -> anyhow::Result<String> {
        let _one = self.lock.lock().await;
        self.take_locked().await
    }

    async fn take_locked(&self) -> anyhow::Result<String> {
        anyhow::ensure!(self.slow.load(Ordering::SeqCst) < 2, TOO_LARGE);
        if !self.git.join("HEAD").exists() {
            std::fs::create_dir_all(&self.git)?;
            self.git(&["init", "-q"]).await?;
            std::fs::create_dir_all(self.git.join("info"))?;
            std::fs::write(self.git.join("info/exclude"), SKIP)?;
        }
        // A git that was cut off leaves its lock behind, and every later snapshot would silently show old files.
        let lock = self.git.join("index.lock");
        if std::fs::metadata(&lock).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > LIMIT * 2)) {
            let _ = std::fs::remove_file(&lock);
        }
        if let Err(e) = self.git(&["add", "-A", "--ignore-errors", "."]).await {
            let e = e.to_string();
            if e == TOO_LARGE {
                self.slow.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(400)).await;
                let _ = std::fs::remove_file(&lock);
                anyhow::bail!(e);
            }
            // Files that are locked or vanish midway shouldn't cost the whole snapshot. Anything else should.
            anyhow::ensure!(!e.contains("index.lock") && !e.contains("isn’t installed") && self.git.join("index").exists(), e);
        }
        Ok(self.git(&["write-tree"]).await?.trim().to_string())
    }

    /// What differs from `a` to `b`.
    pub async fn differences(&self, a: &str, b: &str) -> anyhow::Result<Arc<Differences>> {
        if a == b {
            return Ok(Default::default());
        }
        let key = (a.to_string(), b.to_string());
        if let Some(d) = self.known.lock().unwrap().get(&key) {
            return Ok(d.clone());
        }
        let raw = self.git(&["diff-tree", "-r", "--raw", "--no-abbrev", "--no-renames", a, b]).await?;
        let d: Differences = raw
            .lines()
            .filter_map(|l| {
                let (info, path) = l.strip_prefix(':')?.split_once('\t')?;
                let w: Vec<&str> = info.split(' ').collect();
                Some((path.to_string(), Side { mode: w.first()?.to_string(), blob: w.get(2)?.to_string(), blob_after: w.get(3)?.to_string() }))
            })
            .collect();
        let d = Arc::new(d);
        let mut known = self.known.lock().unwrap();
        if known.len() > 500 {
            known.clear();
        }
        known.insert(key, d.clone());
        Ok(d)
    }

    /// A state like `now`, but with the given files as they were before.
    pub async fn compose(&self, now: &str, old: &[(&str, &Side)]) -> anyhow::Result<String> {
        if old.is_empty() {
            return Ok(now.into());
        }
        let index = self.git.join(crate::util::id("index"));
        let work = async {
            self.git_with(&["read-tree", now], None, Some(&index), LIMIT).await?;
            // Deletions first, so a file can take the place of a folder.
            let mut lines: Vec<(bool, String)> = old.iter().map(|(p, s)| (s.mode != "000000", format!("{} {}\t{p}\n", if s.mode == "000000" { "0" } else { &s.mode }, s.blob))).collect();
            lines.sort();
            self.git_with(&["update-index", "--add", "--replace", "--index-info"], Some(lines.into_iter().map(|l| l.1).collect()), Some(&index), LIMIT).await?;
            self.git_with(&["write-tree"], None, Some(&index), LIMIT).await
        };
        let tree = work.await;
        let _ = std::fs::remove_file(&index);
        let _ = std::fs::remove_file(index.with_extension("lock"));
        Ok(tree?.trim().into())
    }

    /// Which of these states are no longer stored.
    pub async fn missing(&self, trees: &[String]) -> HashSet<String> {
        if trees.is_empty() {
            return Default::default();
        }
        match self.git_with(&["cat-file", "--batch-check"], Some(trees.join("\n") + "\n"), None, LIMIT).await {
            Ok(out) => out.lines().filter_map(|l| l.strip_suffix(" missing")).map(String::from).collect(),
            Err(_) => trees.iter().cloned().collect(),
        }
    }

    /// The files among these that snapshots leave out.
    pub async fn ignored(&self, paths: &[String]) -> Vec<String> {
        if paths.is_empty() {
            return vec![];
        }
        self.git_with(&["check-ignore", "--stdin"], Some(paths.join("\n") + "\n"), None, LIMIT).await.unwrap_or_default().lines().map(String::from).collect()
    }

    pub async fn files(&self, a: &str, b: &str) -> anyhow::Result<Vec<FileStat>> {
        let kinds = self.git(&["diff", "--name-status", "--no-renames", a, b]).await?;
        let counts = self.git(&["diff", "--numstat", "--no-renames", a, b]).await?;
        let mut out: Vec<FileStat> = counts
            .lines()
            .filter_map(|l| {
                let mut p = l.splitn(3, '\t');
                Some(FileStat { added: p.next()?.parse().unwrap_or(0), removed: p.next()?.parse().unwrap_or(0), path: p.next()?.into(), kind: "modified".into() })
            })
            .collect();
        for l in kinds.lines() {
            if let Some((k, path)) = l.split_once('\t') {
                if let Some(f) = out.iter_mut().find(|f| f.path == path) {
                    f.kind = match k { "A" => "added", "D" => "deleted", _ => "modified" }.into();
                }
            }
        }
        Ok(out)
    }

    /// A recorded file as text, to show what lies around a change.
    pub async fn text(&self, blob: &str) -> anyhow::Result<String> {
        anyhow::ensure!((7..=64).contains(&blob.len()) && blob.bytes().all(|b| b.is_ascii_hexdigit()), "This isn’t a recorded file.");
        let size: u64 = self.git(&["cat-file", "-s", blob]).await?.trim().parse()?;
        anyhow::ensure!(size < 3_000_000, "This file is too large to show more of it here.");
        self.git(&["cat-file", "blob", blob]).await
    }

    pub async fn patch(&self, a: &str, b: &str, path: Option<&str>) -> anyhow::Result<String> {
        let mut args = vec!["diff", "--no-color", "--no-ext-diff", "--no-renames", "-U3", a, b, "--"];
        args.extend(path);
        self.git(&args).await
    }

    /// Puts the named files back to an earlier state. `seen` is the state the user decided on: what changed since then stays.
    pub async fn restore(&self, to: &str, seen: &str, paths: &[String]) -> anyhow::Result<Restored> {
        let _one = self.lock.lock().await;
        let now = self.take_locked().await?;
        let (diff, newer) = (self.differences(to, &now).await?, self.differences(seen, &now).await?);
        let mut out = Restored::default();
        for p in paths.iter().filter(|p| diff.contains_key(*p)) {
            if newer.contains_key(p) { &mut out.kept } else { &mut out.done }.push(p.clone());
        }
        let (added, back): (Vec<&String>, Vec<&String>) = out.done.iter().partition(|p| diff[*p].mode == "000000");
        for p in added {
            let _ = std::fs::remove_file(self.work.join(p));
        }
        if !back.is_empty() {
            let list: String = back.iter().map(|p| format!("{p}\0")).collect();
            let _ = self.git_with(&["--literal-pathspecs", "restore", &format!("--source={to}"), "--worktree", "--pathspec-from-file=-", "--pathspec-file-nul"], Some(list), None, LIMIT).await;
        }
        // Look instead of trusting the exit code: a file that is open in another program can't be replaced.
        let after = self.take_locked().await?;
        let left = self.differences(to, &after).await?;
        let stuck: Vec<&str> = out.done.iter().filter(|p| left.contains_key(*p)).map(String::as_str).collect();
        anyhow::ensure!(stuck.is_empty(), "Couldn’t restore {}. Close the program that uses {} and try again.", stuck.join(", "), if stuck.len() == 1 { "it" } else { "them" });
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn records_and_restores() {
        let t = tempfile::tempdir().unwrap();
        let work = t.path().join("p");
        std::fs::create_dir(&work).unwrap();
        let s = Shadow::at(t.path().join("g"), work.clone());
        std::fs::write(work.join("a.txt"), "one\r\n").unwrap();
        std::fs::write(work.join("gone.txt"), "x\n").unwrap();
        let a = s.take().await.unwrap();
        std::fs::write(work.join("a.txt"), "two\r\n").unwrap();
        std::fs::write(work.join("new é.txt"), "n\n").unwrap();
        std::fs::remove_file(work.join("gone.txt")).unwrap();
        let b = s.take().await.unwrap();
        let f = s.files(&a, &b).await.unwrap();
        assert_eq!(f.iter().map(|f| f.kind.as_str()).collect::<Vec<_>>(), ["modified", "deleted", "added"]);
        assert!(s.patch(&a, &b, Some("a.txt")).await.unwrap().contains("+two"));
        let all: Vec<String> = f.iter().map(|f| f.path.clone()).collect();
        assert_eq!(s.restore(&a, &b, &all).await.unwrap().done.len(), 3);
        // Line endings must come back exactly as they were.
        assert_eq!(std::fs::read(work.join("a.txt")).unwrap(), b"one\r\n");
        assert!(work.join("gone.txt").exists() && !work.join("new é.txt").exists());
    }

    #[test]
    fn refuses_home_and_drive_roots() {
        assert!(Shadow::new(Path::new("C:\\")).err().unwrap().contains("drive"));
        assert!(Shadow::new(&dirs::home_dir().unwrap()).err().unwrap().contains("user folder"));
    }

    #[tokio::test]
    async fn a_file_changed_after_the_look_is_kept() {
        let t = tempfile::tempdir().unwrap();
        let work = t.path().join("p");
        std::fs::create_dir(&work).unwrap();
        let s = Shadow::at(t.path().join("g"), work.clone());
        std::fs::write(work.join("a"), "1").unwrap();
        std::fs::write(work.join("b"), "1").unwrap();
        let a = s.take().await.unwrap();
        std::fs::write(work.join("a"), "22").unwrap();
        std::fs::write(work.join("b"), "22").unwrap();
        let b = s.take().await.unwrap();
        std::fs::write(work.join("b"), "mine").unwrap();
        let r = s.restore(&a, &b, &["a".into(), "b".into()]).await.unwrap();
        assert_eq!((r.done, r.kept), (vec!["a".to_string()], vec!["b".to_string()]));
        assert_eq!(std::fs::read(work.join("b")).unwrap(), b"mine");
    }

    #[tokio::test]
    async fn cleaning_keeps_only_what_sessions_need() {
        async fn store(t: &Path) -> (PathBuf, PathBuf, Shadow, Vec<String>) {
            let (work, g) = (t.join("p"), t.join("g"));
            std::fs::create_dir(&work).unwrap();
            let s = Shadow::at(g.clone(), work.clone());
            let mut trees = vec![];
            for i in 0..3 {
                std::fs::write(work.join("a"), format!("state {i}")).unwrap();
                trees.push(s.take().await.unwrap());
            }
            (work, g, s, trees)
        }
        let t = tempfile::tempdir().unwrap();
        let (_, g, s, trees) = store(t.path()).await;
        clean(&g, Some(&trees[..1])).await;
        assert!(g.join("cleaned").exists() && s.missing(&trees).await.is_empty(), "the last day always stays");

        let t = tempfile::tempdir().unwrap();
        let (work, g, s, trees) = store(t.path()).await;
        // Pretend it all happened two days ago.
        let old = std::time::SystemTime::now() - Duration::from_secs(2 * 86_400);
        for e in ignore::WalkBuilder::new(&g).standard_filters(false).build().flatten().filter(|e| e.path().is_file()) {
            let mut p = std::fs::metadata(e.path()).unwrap().permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            p.set_readonly(false);
            std::fs::set_permissions(e.path(), p).unwrap();
            std::fs::File::options().write(true).open(e.path()).unwrap().set_modified(old).unwrap();
        }
        clean(&g, Some(&trees[..1])).await;
        let gone = s.missing(&trees).await;
        assert!(!gone.contains(&trees[0]) && gone.contains(&trees[1]), "{gone:?}");
        // The kept state can still be restored, and new snapshots work.
        let now = s.take().await.unwrap();
        s.restore(&trees[0], &now, &["a".into()]).await.unwrap();
        assert_eq!(std::fs::read(work.join("a")).unwrap(), b"state 0");
        // Without any session, the whole store goes, but not on its first day.
        std::fs::remove_file(g.join("cleaned")).unwrap();
        clean(&g, None).await;
        assert!(g.exists());
        std::fs::File::options().write(true).open(g.join("index")).unwrap().set_modified(old).unwrap();
        clean(&g, None).await;
        assert!(!g.exists());
    }

    #[tokio::test]
    async fn a_left_over_lock_doesnt_freeze_snapshots() {
        let t = tempfile::tempdir().unwrap();
        let work = t.path().join("p");
        std::fs::create_dir(&work).unwrap();
        let s = Shadow::at(t.path().join("g"), work.clone());
        std::fs::write(work.join("a"), "1").unwrap();
        let a = s.take().await.unwrap();
        let lock = t.path().join("g/index.lock");
        let f = std::fs::File::create(&lock).unwrap();
        std::fs::write(work.join("a"), "22").unwrap();
        // Somebody may still be using a fresh lock: say so instead of returning the old state.
        assert!(s.take().await.is_err());
        f.set_modified(std::time::SystemTime::now() - Duration::from_secs(600)).unwrap();
        drop(f);
        assert_ne!(s.take().await.unwrap(), a);
    }
}
