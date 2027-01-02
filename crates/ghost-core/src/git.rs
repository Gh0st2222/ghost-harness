//! The project's own Git repository: what is uncommitted, committing and pushing for the user, and separate working copies.
//!
//! Undo has its own repository in `checkpoint.rs` and never goes through here.

use crate::util::{clip, home, id, is_inside, now_ms};
use anyhow::{bail, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

const QUICK: Duration = Duration::from_secs(20);
/// Hooks and large checkouts take their time.
pub(crate) const LONG: Duration = Duration::from_secs(600);

pub(crate) struct Ran {
    pub ok: bool,
    pub out: String,
    pub err: String,
}

pub(crate) async fn run(dir: &Path, args: &[&str], input: Option<String>, limit: Duration) -> anyhow::Result<Ran> {
    let mut cmd = tokio::process::Command::new("git");
    cmd.args(["-c", "core.quotepath=false", "-c", "core.longpaths=true"]).args(args).current_dir(dir);
    // Nobody could answer a question or close an editor here.
    cmd.env("GIT_TERMINAL_PROMPT", "0").env("GIT_EDITOR", "true").env("GIT_PAGER", "cat").env("LC_ALL", "C").env_remove("GHOST_API_KEY");
    cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(crate::util::NO_WINDOW);
    let work = async {
        let mut child = cmd.spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound && dir.is_dir() { anyhow::anyhow!("Git isn’t installed") } else { e.into() })?;
        let feed = child.stdin.take().zip(input).map(|(mut pipe, text)| tokio::spawn(async move { pipe.write_all(text.as_bytes()).await }));
        let out = child.wait_with_output().await?;
        if let Some(f) = feed {
            let _ = f.await;
        }
        anyhow::Ok(out)
    };
    let o = tokio::time::timeout(limit, work).await.map_err(|_| anyhow::anyhow!("Git took longer than {} seconds", limit.as_secs()))??;
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    Ok(Ran { ok: o.status.success(), out: text(&o.stdout), err: text(&o.stderr) })
}

/// The output, or git's own words as the error.
async fn git(dir: &Path, args: &[&str]) -> anyhow::Result<String> {
    said(run(dir, args, None, QUICK).await?)
}

/// The commits since a moment, in seconds. 0 where there is no Git.
pub async fn count_since(dir: &Path, since: i64) -> u32 {
    git(dir, &["rev-list", "--count", &format!("--since={since}"), "HEAD"]).await.ok().and_then(|n| n.trim().parse().ok()).unwrap_or(0)
}

pub(crate) fn said(r: Ran) -> anyhow::Result<String> {
    if r.ok {
        return Ok(r.out);
    }
    let both = format!("{}\n{}", r.err.trim(), r.out.trim());
    bail!("{}", clip(both.trim(), 900))
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Loose {
    /// Relative to the project folder, like everywhere else.
    pub path: String,
    pub new: bool,
}

/// What the user needs to know before committing.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Repo {
    /// None while no branch is checked out.
    pub branch: Option<String>,
    /// False in a repository without a single commit.
    pub commits: bool,
    pub upstream: Option<String>,
    pub remote: Option<String>,
    /// Commits that aren't on the remote yet.
    pub ahead: u32,
    pub behind: u32,
    /// "merge", "rebase", "cherry-pick" or "revert" while one is unfinished.
    pub busy: Option<String>,
    pub files: Vec<Loose>,
    /// Uncommitted files of the repository outside the project folder.
    pub elsewhere: u32,
}

struct Place {
    prefix: String,
    git_dir: PathBuf,
}

async fn place(project: &Path) -> Option<Place> {
    let out = git(project, &["rev-parse", "--show-prefix", "--absolute-git-dir"]).await.ok()?;
    let mut l = out.lines();
    Some(Place { prefix: l.next()?.to_string(), git_dir: l.next()?.into() })
}

/// None when the folder isn't in a repository.
pub async fn status(project: &Path) -> anyhow::Result<Option<Repo>> {
    let Some(p) = place(project).await else { return Ok(None) };
    let (raw, remotes) = tokio::join!(git(project, &["--no-optional-locks", "status", "--porcelain=v2", "--branch", "-z", "--untracked-files=all", "--no-renames"]), git(project, &["remote"]));
    let mut r = Repo::default();
    for l in raw?.split('\0') {
        let (kind, rest) = l.split_once(' ').unwrap_or((l, ""));
        let path = match kind {
            "#" => {
                match rest.split_once(' ') {
                    Some(("branch.oid", v)) => r.commits = v != "(initial)",
                    Some(("branch.head", v)) => r.branch = (v != "(detached)").then(|| v.into()),
                    Some(("branch.upstream", v)) => r.upstream = Some(v.into()),
                    Some(("branch.ab", v)) => {
                        let mut n = v.split(' ').map(|x| x[1..].parse().unwrap_or(0));
                        (r.ahead, r.behind) = (n.next().unwrap_or(0), n.next().unwrap_or(0));
                    }
                    _ => {}
                }
                continue;
            }
            "?" => rest,
            "1" => rest.splitn(8, ' ').last().unwrap_or(""),
            "u" => rest.splitn(10, ' ').last().unwrap_or(""),
            _ => continue,
        };
        match path.strip_prefix(&p.prefix) {
            Some(f) => r.files.push(Loose { path: f.into(), new: kind == "?" }),
            None => r.elsewhere += 1,
        }
    }
    let remotes = remotes.unwrap_or_default();
    let of = r.upstream.as_ref().and_then(|u| remotes.lines().find(|n| u.starts_with(&format!("{n}/"))));
    r.remote = of.or(remotes.lines().find(|n| *n == "origin")).or(remotes.lines().next()).map(String::from);
    if r.upstream.is_none() && r.remote.is_some() && r.commits {
        r.ahead = git(project, &["rev-list", "--count", "HEAD", "--not", "--remotes"]).await.ok().and_then(|n| n.trim().parse().ok()).unwrap_or(0);
    }
    r.busy = [("MERGE_HEAD", "merge"), ("rebase-merge", "rebase"), ("rebase-apply", "rebase"), ("CHERRY_PICK_HEAD", "cherry-pick"), ("REVERT_HEAD", "revert")].iter().find(|(f, _)| p.git_dir.join(f).exists()).map(|x| x.1.into());
    Ok(Some(r))
}

fn listed(paths: &[&str]) -> Option<String> {
    Some(paths.iter().map(|p| format!("{p}\0")).collect())
}

/// Commits exactly these files. Whatever else the user has staged stays staged.
pub async fn commit(project: &Path, paths: &[String], message: &str) -> anyhow::Result<String> {
    let message = message.trim();
    ensure!(!message.is_empty(), "Write a message first.");
    let r = status(project).await?.ok_or_else(|| anyhow::anyhow!("This folder isn’t in a Git repository."))?;
    if let Some(b) = r.busy {
        bail!("A {b} is unfinished here. Finish it first, or ask Ghost to.");
    }
    let have: Vec<&Loose> = r.files.iter().filter(|f| paths.contains(&f.path)).collect();
    ensure!(!have.is_empty(), "There is nothing left to commit in these files.");
    let new: Vec<&str> = have.iter().filter(|f| f.new).map(|f| f.path.as_str()).collect();
    let all: Vec<&str> = have.iter().map(|f| f.path.as_str()).collect();
    const FROM: [&str; 2] = ["--pathspec-from-file=-", "--pathspec-file-nul"];
    // Git only commits files by name when it already knows them.
    if !new.is_empty() {
        said(run(project, &["--literal-pathspecs", "add", FROM[0], FROM[1]], listed(&new), QUICK).await?)?;
    }
    let done = run(project, &["--literal-pathspecs", "commit", "-q", "--only", FROM[0], FROM[1], "-m", message], listed(&all), LONG).await;
    let failed = match done {
        Ok(r) if r.ok => None,
        Ok(r) => Some(said(r).unwrap_err()),
        Err(e) => Some(e),
    };
    if let Some(e) = failed {
        if !new.is_empty() {
            let _ = run(project, &["--literal-pathspecs", "rm", "-q", "-f", "--cached", "--ignore-unmatch", FROM[0], FROM[1]], listed(&new), QUICK).await;
        }
        let e = e.to_string();
        if e.contains("Please tell me who you are") || e.contains("empty ident") {
            bail!("Git doesn’t know who you are yet. Run these once in a terminal, with your own details: git config --global user.name \"Your Name\" and git config --global user.email \"you@example.com\".");
        }
        bail!("Nothing was committed. {e}");
    }
    Ok(git(project, &["rev-parse", "--short", "HEAD"]).await?.trim().into())
}

/// What the message for these files should describe, without anything that usually holds secrets.
pub async fn diff_for_message(project: &Path, paths: &[String]) -> anyhow::Result<String> {
    let r = status(project).await?.unwrap_or_default();
    let mine = |f: &&Loose| paths.contains(&f.path) && !crate::perm::is_secret(&project.join(&f.path).to_string_lossy());
    let old: Vec<&str> = r.files.iter().filter(mine).filter(|f| !f.new).map(|f| f.path.as_str()).collect();
    let mut out = String::new();
    if !old.is_empty() {
        // A repository without commits has nothing to compare with.
        let base = if r.commits { "HEAD" } else { "--cached" };
        let mut args = vec!["--literal-pathspecs", "diff", "--no-color", "--no-ext-diff", "--stat", "-p", "-U2", base, "--"];
        args.extend(old.iter().take(200));
        out = git(project, &args).await?;
    }
    for f in r.files.iter().filter(mine).filter(|f| f.new).take(60) {
        let text = std::fs::read(project.join(&f.path)).ok().filter(|b| b.len() < 400_000 && !b.contains(&0)).map(|b| String::from_utf8_lossy(&b).into_owned());
        out.push_str(&format!("\nNew file {}\n{}\n", f.path, clip(text.as_deref().unwrap_or("(not text)"), 2500)));
    }
    let log = git(project, &["log", "-8", "--no-merges", "--format=%s"]).await.unwrap_or_default();
    Ok(format!("Earlier messages in this repository:\n{}\n\nChanges to describe:\n{}", if log.is_empty() { "(none)" } else { &log }, clip(&out, 24_000)))
}

/// Whether the commits can go out as they are. The agent may be moving them at this moment.
pub fn ready(r: &Repo) -> anyhow::Result<()> {
    if let Some(b) = r.busy.as_ref().filter(|_| r.branch.is_none()) {
        bail!("A {b} is under way here, so nothing was sent. Try again when it’s finished.");
    }
    ensure!(r.branch.is_some(), "No branch is checked out here, so nothing was sent.");
    Ok(())
}

/// Sends the current branch to its remote. Returns the page for a pull request, when the server names one.
///
/// `shown` is the branch the user agreed to. The agent may have switched to another one since.
pub async fn push(project: &Path, shown: Option<&str>) -> anyhow::Result<Option<String>> {
    let r = status(project).await?.unwrap_or_default();
    ready(&r)?;
    let (Some(branch), Some(remote)) = (r.branch, r.remote) else { bail!("There is no branch or no remote to push to.") };
    if let Some(s) = shown.filter(|s| *s != branch) {
        bail!("Nothing was pushed. The project is on {branch} now, no longer on {s}.");
    }
    let done = if r.upstream.is_some() { run(project, &["push"], None, LONG).await? } else { run(project, &["push", "-u", &remote, &branch], None, LONG).await? };
    if !done.ok && ["fetch first", "non-fast-forward"].iter().any(|s| done.err.contains(s)) {
        bail!("{} has commits you don’t have yet. Pull them first, or ask Ghost to.", r.upstream.unwrap_or(remote));
    }
    let link = done.err.split_whitespace().find(|w| w.starts_with("https://") && (w.contains("/pull/new/") || w.contains("merge_requests/new"))).map(String::from);
    said(done)?;
    Ok(link)
}

/// The address of a remote, as it is written down and as Git uses it. Settings can turn one into the other.
pub async fn remote_urls(project: &Path, remote: &str) -> Vec<String> {
    let key = format!("remote.{remote}.url");
    let (a, b) = (["config", key.as_str()], ["remote", "get-url", remote]);
    let (a, b) = tokio::join!(git(project, &a), git(project, &b));
    [a, b].into_iter().flatten().map(|u| u.trim().to_string()).collect()
}

/// Looks for new commits on the remote, without changing any file. Nobody is asked to sign in for that.
pub async fn fetch(project: &Path) -> anyhow::Result<()> {
    let Some(remote) = status(project).await?.and_then(|r| r.remote) else { return Ok(()) };
    said(run(project, &["-c", "credential.interactive=false", "fetch", "-q", &remote], None, Duration::from_secs(60)).await?).map(|_| ())
}

/// Takes over the commits of the remote, when that needs no merge.
pub async fn pull(project: &Path) -> anyhow::Result<u32> {
    let r = status(project).await?.unwrap_or_default();
    let Some(upstream) = r.upstream else { bail!("This branch isn’t on the remote yet, so there is nothing to pull.") };
    if let Some(b) = r.busy {
        bail!("A {b} is unfinished here. Finish it first, or ask Ghost to.");
    }
    if r.ahead > 0 && r.behind > 0 {
        bail!("You and {upstream} both have new commits. Ask Ghost to bring them together.");
    }
    let done = run(project, &["merge", "--ff-only", "-q", &upstream], None, LONG).await?;
    if !done.ok && done.err.contains("would be overwritten") {
        bail!("The new commits change files you have uncommitted work in. Commit it first.");
    }
    said(done)?;
    Ok(r.behind)
}

/// What a pull request for this branch should describe: its commits and what they change.
pub async fn branch_for_message(project: &Path, base: &str) -> anyhow::Result<String> {
    let remote = status(project).await?.and_then(|r| r.remote).unwrap_or_default();
    let mut from = String::new();
    for b in [format!("{remote}/{base}"), base.to_string()] {
        if git(project, &["rev-parse", "--verify", "-q", &format!("{b}^{{commit}}")]).await.is_ok() {
            from = b;
            break;
        }
    }
    ensure!(!from.is_empty(), "There is no branch called {base} here.");
    let range = format!("{from}..HEAD");
    let log = git(project, &["log", "--no-merges", "--reverse", "--format=- %s%n%b", "-60", &range]).await?;
    ensure!(!log.trim().is_empty(), "This branch has no commits that {base} doesn’t have.");
    let secret = |p: &&str| !crate::perm::is_secret(&project.join(p).to_string_lossy());
    let names = git(project, &["diff", "--name-only", "--relative", &format!("{from}...HEAD")]).await?;
    let names: Vec<&str> = names.lines().filter(secret).take(200).collect();
    let mut diff = String::new();
    if !names.is_empty() {
        let range = format!("{from}...HEAD");
        let mut args = vec!["--literal-pathspecs", "diff", "--no-color", "--no-ext-diff", "--relative", "--stat", "-p", "-U2", &range, "--"];
        args.extend(names);
        diff = git(project, &args).await?;
    }
    Ok(format!("Commits:\n{}\n\nChanges:\n{}", clip(&log, 6000), clip(&diff, 24_000)))
}

// ---- noticing commits

/// Git's own record of what HEAD did. Reading it costs nothing, so it can be looked at after each step.
fn head_log(project: &Path) -> Option<PathBuf> {
    let at = project.ancestors().map(|d| d.join(".git")).find(|g| g.exists())?;
    let dir = if at.is_dir() { at } else { crate::util::resolve(at.parent()?, std::fs::read_to_string(&at).ok()?.trim().strip_prefix("gitdir:")?.trim()) };
    Some(dir.join("logs").join("HEAD"))
}

/// How long that record is now, to ask later what came after.
pub fn mark(project: &Path) -> u64 {
    head_log(project).and_then(|l| l.metadata().ok()).map_or(0, |m| m.len())
}

/// What the commits say that came since then, and the new mark.
pub fn commits_since(project: &Path, known: u64) -> (Vec<String>, u64) {
    use std::io::{Read, Seek, SeekFrom};
    let now = mark(project);
    if now <= known {
        return (vec![], now);
    }
    let mut new = vec![];
    if let Some(mut f) = head_log(project).and_then(|l| std::fs::File::open(l).ok()) {
        if f.seek(SeekFrom::Start(known)).is_ok() {
            let _ = f.read_to_end(&mut new);
        }
    }
    // Switching to another branch is recorded too, but makes nothing new.
    let made = |l: &str| ["commit", "merge", "cherry-pick", "revert", "rebase", "pull", "am"].iter().any(|w| l.starts_with(w));
    (String::from_utf8_lossy(&new).lines().filter_map(|l| Some(l.split_once('\t')?.1)).filter(|l| made(l)).map(|l| l.split_once(": ").map_or(l, |x| x.1).to_string()).collect(), now)
}

// ---- separate working copies

/// A session's own copy of a project: a Git worktree on its own branch.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Copy {
    /// The project folder the copy was made from.
    pub of: String,
    /// The top folder of the copy. The session's project can be a folder in it.
    pub root: String,
    pub branch: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct CopyState {
    /// False when somebody deleted the folder.
    pub exists: bool,
    pub uncommitted: u32,
    /// Commits that the project doesn't have yet.
    pub ahead: u32,
    /// The branch checked out in the project, where the work would go.
    pub target: Option<String>,
}

/// Where copies are kept.
pub fn copies() -> PathBuf {
    home().join("copies")
}

/// "[ui] Fix the login page!" becomes "fix-the-login-page".
fn slug(name: &str) -> String {
    let name = name.trim_start();
    let name = if name.starts_with('[') { name.split_once(']').map_or(name, |x| x.1) } else { name };
    let mut out = String::new();
    for w in name.lines().next().unwrap_or("").split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).take(6) {
        if out.len() + w.len() > 40 {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.push_str(&w.to_lowercase());
    }
    if out.is_empty() { "work".into() } else { out }
}

/// Makes a copy that starts from the project's last commit. Returns the folder that matches the project, too.
pub async fn copy_add(copies: &Path, project: &Path, name: &str) -> anyhow::Result<(PathBuf, Copy)> {
    let p = place(project).await.ok_or_else(|| anyhow::anyhow!("A copy needs a Git repository, and this folder isn’t in one."))?;
    ensure!(git(project, &["rev-parse", "--verify", "-q", "HEAD"]).await.is_ok(), "This repository has no commit yet, so there is nothing to copy.");
    let top = git(project, &["rev-parse", "--show-toplevel"]).await?;
    let repo = Path::new(top.trim()).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "project".into());
    let taken = git(project, &["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"]).await?.to_lowercase();
    // Git can't keep "ghost/x" next to a branch that is called "ghost".
    let start = format!("ghost{}{}", if taken.lines().any(|b| b == "ghost") { "-" } else { "/" }, slug(name));
    let branch = (1..).map(|n| if n == 1 { start.clone() } else { format!("{start}-{n}") }).find(|b| !taken.lines().any(|t| t == b || t.starts_with(&format!("{b}/")))).unwrap_or(start);
    let short: String = id("c").chars().rev().take(5).collect();
    let root = copies.join(format!("{}-{short}", clip(&repo, 40).trim_end_matches('.')));
    std::fs::create_dir_all(copies)?;
    let shown = root.to_string_lossy().to_string();
    let made = run(project, &["worktree", "add", "--no-track", "-b", &branch, &shown, "HEAD"], None, LONG).await.and_then(said);
    let copy = Copy { of: project.to_string_lossy().into(), root: shown, branch };
    if let Err(e) = made {
        // Half a copy is no use to anyone. The branch is new, so nothing hangs on it.
        let _ = std::fs::remove_dir_all(&root);
        let _ = git(project, &["worktree", "prune"]).await;
        let _ = git(project, &["branch", "-D", &copy.branch]).await;
        bail!("The copy couldn’t be made. {e}");
    }
    let inside = root.join(p.prefix.trim_end_matches('/').replace('/', "\\"));
    std::fs::create_dir_all(&inside)?;
    Ok((if p.prefix.is_empty() { root } else { inside }, copy))
}

pub async fn copy_state(c: &Copy) -> anyhow::Result<CopyState> {
    let (of, root) = (Path::new(&c.of), Path::new(&c.root));
    let exists = root.join(".git").exists();
    let loose = async { if exists { status(root).await } else { Ok(None) } };
    let range = format!("HEAD..{}", c.branch);
    let count = ["rev-list", "--count", range.as_str(), "--"];
    let (loose, target, ahead) = tokio::join!(loose, git(of, &["symbolic-ref", "--short", "-q", "HEAD"]), git(of, &count));
    Ok(CopyState { exists, uncommitted: loose?.map_or(0, |r| r.files.len() as u32), ahead: ahead.ok().and_then(|n| n.trim().parse().ok()).unwrap_or(0), target: target.ok().map(|t| t.trim().into()) })
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Merged {
    pub into: String,
    /// Files both sides changed in the same place. Then nothing was merged.
    pub conflicts: Vec<String>,
}

/// Brings the commits of a copy into the branch that is checked out in the project.
pub async fn copy_merge(c: &Copy) -> anyhow::Result<Merged> {
    let of = Path::new(&c.of);
    let state = copy_state(c).await?;
    ensure!(state.uncommitted == 0, "Commit the changes in the copy first.");
    let into = state.target.ok_or_else(|| anyhow::anyhow!("The project has no branch checked out, so there is nothing to merge into."))?;
    let repo = status(of).await?.unwrap_or_default();
    if let Some(b) = repo.busy {
        bail!("A {b} is unfinished in the project. Finish it first.");
    }
    // Tried on the side first, so a conflict never touches the project.
    let try_it = run(of, &["merge-tree", "--write-tree", "--name-only", "--no-messages", "HEAD", &c.branch], None, QUICK * 3).await?;
    if !try_it.ok {
        let conflicts: Vec<String> = try_it.out.lines().skip(1).filter(|l| !l.is_empty()).map(String::from).collect();
        ensure!(!conflicts.is_empty(), "The merge couldn’t be tried. {}", clip(try_it.err.trim(), 400));
        return Ok(Merged { into, conflicts });
    }
    let r = run(of, &["merge", "--no-edit", &c.branch], None, LONG).await?;
    if !r.ok {
        if status(of).await?.is_some_and(|r| r.busy.is_some()) {
            let _ = git(of, &["merge", "--abort"]).await;
        }
        let text = format!("{}\n{}", r.err, r.out);
        let blocked: Vec<&str> = text.lines().filter(|l| l.starts_with('\t')).map(str::trim).collect();
        if text.contains("would be overwritten") && !blocked.is_empty() {
            bail!("The project has uncommitted changes in {} that the merge would touch. Commit or undo them first. Nothing was merged.", blocked.join(", "));
        }
        bail!("Nothing was merged. {}", clip(text.trim(), 600));
    }
    Ok(Merged { into, conflicts: vec![] })
}

/// Deletes the folder of a copy. The branch goes too, unless it holds commits the project doesn't have.
pub async fn copy_remove(copies: &Path, c: &Copy) -> anyhow::Result<()> {
    let root = PathBuf::from(&c.root);
    ensure!(is_inside(&root, copies) && root != copies, "That isn’t one of Ghost’s copies.");
    if root.exists() {
        // Moving fails as a whole while a program uses the folder, before anything is deleted.
        let aside = copies.join(format!("deleted-{}", now_ms()));
        let mut moved = std::fs::rename(&root, &aside);
        for _ in 0..20 {
            if moved.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
            moved = std::fs::rename(&root, &aside);
        }
        ensure!(moved.is_ok(), "A program still uses the copy in {}. Close it and try again.", root.display());
        // Not `git worktree remove`: that follows links to other folders and would empty them.
        tokio::task::spawn_blocking(move || std::fs::remove_dir_all(aside)).await??;
        // What an earlier deletion left behind when the app was closed in the middle of it.
        let old: Vec<PathBuf> = std::fs::read_dir(copies)?.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("deleted-")).map(|e| e.path()).collect();
        tokio::task::spawn_blocking(move || old.iter().for_each(|p| drop(std::fs::remove_dir_all(p)))).await?;
    }
    let of = Path::new(&c.of);
    let _ = git(of, &["worktree", "prune"]).await;
    let range = format!("HEAD..{}", c.branch);
    if git(of, &["rev-list", "--count", &range, "--"]).await.is_ok_and(|n| n.trim() == "0") {
        let _ = git(of, &["branch", "-D", &c.branch]).await;
    }
    Ok(())
}

// ---- a team's shared version

/// What one task changed.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Stat {
    pub files: u32,
    pub added: u32,
    pub removed: u32,
}

/// What became of a task's work when it was brought into the shared version.
#[derive(Clone, Debug, Default)]
pub struct Taken {
    /// None when there was nothing to commit.
    pub commit: Option<String>,
    /// Files both sides changed in the same place. Then nothing was brought in.
    pub conflicts: Vec<String>,
}

pub async fn head(dir: &Path) -> anyhow::Result<String> {
    Ok(git(dir, &["rev-parse", "HEAD"]).await?.trim().to_string())
}

/// Whether teams and copies can work on this folder: it's in a repository that has a commit.
pub async fn has_commit(dir: &Path) -> bool {
    git(dir, &["rev-parse", "--verify", "-q", "HEAD"]).await.is_ok()
}

/// Files that are still in conflict.
async fn unmerged(dir: &Path) -> Vec<String> {
    git(dir, &["diff", "--name-only", "--diff-filter=U"]).await.unwrap_or_default().lines().map(String::from).collect()
}

/// Files of an unfinished merge that still hold both versions.
pub async fn still_marked(dir: &Path) -> Vec<String> {
    let marked = |f: &String| std::fs::read(dir.join(f)).is_ok_and(|b| b.split(|c| *c == b'\n').any(|l| l.starts_with(b"<<<<<<< ") || l.starts_with(b">>>>>>> ")));
    unmerged(dir).await.into_iter().filter(marked).collect()
}

/// New files that nobody committed yet, and how large they are together.
pub async fn new_files(dir: &Path) -> (Vec<String>, u64) {
    let all: Vec<String> = git(dir, &["ls-files", "--others", "--exclude-standard", "-z"]).await.unwrap_or_default().split('\0').filter(|f| !f.is_empty()).map(String::from).collect();
    let size = all.iter().filter_map(|f| std::fs::metadata(dir.join(f)).ok()).map(|m| m.len()).sum();
    (all, size)
}

/// Commits everything in a team's copy, and finishes a merge that waits there. Returns where the copy then stands.
/// The user's hooks run when the work goes into the shared version, not for these steps in between.
pub async fn keep_all(dir: &Path, message: &str) -> anyhow::Result<String> {
    said(run(dir, &["add", "-A"], None, LONG).await?)?;
    let merging = git(dir, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).await.is_ok();
    if merging || !run(dir, &["diff", "--cached", "--quiet"], None, LONG).await?.ok {
        said(run(dir, &["commit", "-q", "--no-verify", "-F", "-"], Some(message.into()), LONG).await?)?;
    }
    head(dir).await
}

/// Brings another state into a copy. Returns the files that now hold both versions, for the agent to solve.
pub async fn catch_up(dir: &Path, with: &str) -> anyhow::Result<Vec<String>> {
    let r = run(dir, &["merge", "--no-edit", "--no-verify", "-q", with], None, LONG).await?;
    if r.ok {
        return Ok(vec![]);
    }
    let both = unmerged(dir).await;
    if both.is_empty() {
        let _ = git(dir, &["merge", "--abort"]).await;
        said(r)?;
    }
    Ok(both)
}

/// Sets a copy to a state. Whatever it held must have been kept before.
pub async fn go_to(dir: &Path, state: &str) -> anyhow::Result<()> {
    said(run(dir, &["reset", "-q", "--hard", state], None, LONG).await?).map(|_| ())
}

/// Takes away what something left in a copy whose work is all committed. Files Git ignores stay.
pub async fn clear_up(dir: &Path) -> anyhow::Result<()> {
    go_to(dir, "HEAD").await?;
    said(run(dir, &["clean", "-q", "-f", "-d"], None, LONG).await?).map(|_| ())
}

/// Brings a task's work into the shared version as one commit.
pub async fn take(dir: &Path, work: &str, message: &str) -> anyhow::Result<Taken> {
    let try_it = run(dir, &["merge-tree", "--write-tree", "--name-only", "--no-messages", "HEAD", work], None, QUICK * 3).await?;
    if !try_it.ok {
        let conflicts: Vec<String> = try_it.out.lines().skip(1).filter(|l| !l.is_empty()).map(String::from).collect();
        ensure!(!conflicts.is_empty(), "The merge couldn’t be tried. {}", clip(try_it.err.trim(), 400));
        return Ok(Taken { conflicts, ..Default::default() });
    }
    let done = async {
        said(run(dir, &["merge", "-q", "--squash", work], None, LONG).await?)?;
        if run(dir, &["diff", "--cached", "--quiet"], None, LONG).await?.ok {
            return anyhow::Ok(None);
        }
        said(run(dir, &["commit", "-q", "-F", "-"], Some(message.into()), LONG).await?)?;
        head(dir).await.map(Some)
    };
    match done.await {
        Ok(commit) => Ok(Taken { commit, conflicts: vec![] }),
        Err(e) => {
            // For example, a hook refused the commit. The shared version stays as it was.
            let _ = git(dir, &["reset", "-q", "--hard", "HEAD"]).await;
            Err(e)
        }
    }
}

/// What a state changed since it left another one.
pub async fn stat(dir: &Path, from: &str, to: &str) -> Stat {
    let mut s = Stat::default();
    for l in run(dir, &["diff", "--numstat", &format!("{from}...{to}")], None, LONG).await.map(|r| r.out).unwrap_or_default().lines() {
        let mut w = l.split('\t').map(|n| n.parse().unwrap_or(0u32));
        s.files += 1;
        s.added += w.next().unwrap_or(0);
        s.removed += w.next().unwrap_or(0);
    }
    s
}

/// The changes between two states as text: a list of files, then the patch.
pub async fn changes(dir: &Path, from: &str, to: &str, paths: &[String]) -> anyhow::Result<(String, String)> {
    let range = format!("{from}...{to}");
    let with = |first: &[&str]| -> Vec<String> { first.iter().map(|s| s.to_string()).chain([range.clone(), "--".into()]).chain(paths.iter().cloned()).collect() };
    let (list, patch) = (with(&["diff", "--stat=100", "--stat-count=60"]), with(&["diff"]));
    let (list, patch): (Vec<&str>, Vec<&str>) = (list.iter().map(String::as_str).collect(), patch.iter().map(String::as_str).collect());
    let (a, b) = tokio::join!(run(dir, &list, None, LONG), run(dir, &patch, None, LONG));
    Ok((said(a?)?, said(b?)?))
}

/// A name for a state, so Git doesn't throw it away.
pub async fn name_state(dir: &Path, name: &str, state: &str) -> anyhow::Result<()> {
    git(dir, &["update-ref", &format!("refs/ghost/{name}"), state]).await.map(|_| ())
}

pub async fn drop_states(dir: &Path, under: &str) {
    for r in git(dir, &["for-each-ref", "--format=%(refname)", &format!("refs/ghost/{under}/")]).await.unwrap_or_default().lines() {
        let _ = git(dir, &["update-ref", "-d", r]).await;
    }
}

/// An agent's branch is only where it works. What counts is in the shared version, or has a name of its own.
pub async fn drop_branch(dir: &Path, branch: &str) {
    let _ = git(dir, &["branch", "-D", branch]).await;
}

/// How many commits `to` has that `from` doesn't.
pub async fn between(dir: &Path, from: &str, to: &str) -> u32 {
    git(dir, &["rev-list", "--count", &format!("{from}..{to}")]).await.ok().and_then(|n| n.trim().parse().ok()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn repo() -> (tempfile::TempDir, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("tide clock");
        std::fs::create_dir(&p).unwrap();
        for a in [&["init", "-q", "-b", "main"][..], &["config", "user.name", "T"], &["config", "user.email", "t@example.invalid"], &["config", "core.autocrlf", "false"], &["config", "commit.gpgsign", "false"]] {
            git(&p, a).await.unwrap();
        }
        put(&p, "a.txt", "one\ntwo\nthree\n");
        put(&p, "sub/b.txt", "b\n");
        commit(&p, &["a.txt".into(), "sub/b.txt".into()], "Start").await.unwrap();
        (t, p)
    }
    fn put(p: &Path, f: &str, text: &str) {
        std::fs::create_dir_all(p.join(f).parent().unwrap()).unwrap();
        std::fs::write(p.join(f), text).unwrap();
    }
    fn names(r: &Repo) -> Vec<&str> {
        r.files.iter().map(|f| f.path.as_str()).collect()
    }

    #[tokio::test]
    async fn pulls_only_without_a_merge() {
        let (t, p) = repo().await;
        let far = t.path().join("far.git");
        git(t.path(), &["init", "-q", "--bare", "-b", "main", "far.git"]).await.unwrap();
        git(&p, &["remote", "add", "origin", &far.to_string_lossy()]).await.unwrap();
        push(&p, None).await.unwrap();
        git(t.path(), &["clone", "-q", "far.git", "other"]).await.unwrap();
        let o = t.path().join("other");
        for a in [["config", "user.name", "O"], ["config", "user.email", "o@example.invalid"]] {
            git(&o, &a).await.unwrap();
        }
        put(&o, "a.txt", "theirs\n");
        commit(&o, &["a.txt".into()], "Theirs").await.unwrap();
        push(&o, Some("main")).await.unwrap();
        fetch(&p).await.unwrap();
        assert_eq!(status(&p).await.unwrap().unwrap().behind, 1);
        // Uncommitted work is never lost.
        put(&p, "a.txt", "mine\n");
        assert!(pull(&p).await.unwrap_err().to_string().contains("Commit it first"));
        assert_eq!(std::fs::read_to_string(p.join("a.txt")).unwrap(), "mine\n");
        git(&p, &["checkout", "-q", "a.txt"]).await.unwrap();
        assert_eq!(pull(&p).await.unwrap(), 1);
        assert_eq!(std::fs::read_to_string(p.join("a.txt")).unwrap().trim(), "theirs");
        // Two sides with new commits are left to the agent.
        put(&o, "a.txt", "theirs 2\n");
        commit(&o, &["a.txt".into()], "Theirs 2").await.unwrap();
        push(&o, None).await.unwrap();
        git(&p, &["switch", "-q", "-c", "tide"]).await.unwrap();
        put(&p, "c.txt", "c\n");
        put(&p, ".env", "KEY=hidden\n");
        commit(&p, &["c.txt".into(), ".env".into()], "Add c").await.unwrap();
        let text = branch_for_message(&p, "main").await.unwrap();
        assert!(text.contains("Add c") && text.contains("c.txt") && !text.contains("hidden"), "{text}");
        git(&p, &["switch", "-q", "main"]).await.unwrap();
        git(&p, &["merge", "-q", "tide"]).await.unwrap();
        fetch(&p).await.unwrap();
        assert!(pull(&p).await.unwrap_err().to_string().contains("both have new commits"));
    }

    /// The agent may be at work while the user pushes.
    #[tokio::test]
    async fn pushes_only_the_branch_that_was_shown() {
        let (t, p) = repo().await;
        let far = t.path().join("far.git");
        git(t.path(), &["init", "-q", "--bare", "-b", "main", "far.git"]).await.unwrap();
        git(&p, &["remote", "add", "origin", &far.to_string_lossy()]).await.unwrap();
        git(&p, &["switch", "-q", "-c", "tide"]).await.unwrap();
        assert!(push(&p, Some("main")).await.unwrap_err().to_string().contains("on tide now"));
        assert_eq!(git(&far, &["branch", "--list"]).await.unwrap(), "");
        git(&p, &["checkout", "-q", "--detach"]).await.unwrap();
        assert!(ready(&status(&p).await.unwrap().unwrap()).is_err() && push(&p, Some("tide")).await.is_err());
        git(&p, &["switch", "-q", "tide"]).await.unwrap();
        push(&p, Some("tide")).await.unwrap();
        assert_eq!(git(&far, &["branch", "--list"]).await.unwrap().trim(), "tide");
        // Uncommitted work stays as it is.
        put(&p, "a.txt", "half\n");
        assert!(push(&p, Some("tide")).await.is_ok() && names(&status(&p).await.unwrap().unwrap()) == ["a.txt"]);
    }

    #[tokio::test]
    async fn commits_only_the_chosen_files() {
        let (_t, p) = repo().await;
        put(&p, "a.txt", "ghost\n");
        put(&p, "new é [1].txt", "n\n");
        put(&p, "mine.txt", "m\n");
        put(&p, "sub/b.txt", "staged by the user\n");
        std::fs::remove_file(p.join("a.txt")).unwrap();
        git(&p, &["add", "sub/b.txt"]).await.unwrap();
        commit(&p, &["a.txt".into(), "new é [1].txt".into(), "unchanged".into()], "Two files\n\nWith a reason").await.unwrap();
        let shown = git(&p, &["show", "--name-only", "--format=%B", "HEAD"]).await.unwrap();
        assert!(shown.contains("With a reason") && shown.contains("a.txt") && shown.contains("new é [1].txt") && !shown.contains("b.txt") && !shown.contains("mine"), "{shown}");
        assert_eq!(git(&p, &["diff", "--cached", "--name-only"]).await.unwrap().trim(), "sub/b.txt");
        let r = status(&p).await.unwrap().unwrap();
        assert_eq!((names(&r), r.branch.as_deref(), r.commits), (vec!["sub/b.txt", "mine.txt"], Some("main"), true));
        // Seen from a folder inside, paths start there.
        let r = status(&p.join("sub")).await.unwrap().unwrap();
        assert_eq!((names(&r), r.elsewhere), (vec!["b.txt"], 1));
    }

    #[tokio::test]
    async fn a_refused_commit_leaves_the_index_alone() {
        let (_t, p) = repo().await;
        put(&p, "new.txt", "n\n");
        put(&p, ".git/hooks/pre-commit", "#!/bin/sh\necho 'the linter found a mistake' >&2\nexit 1\n");
        let e = commit(&p, &["new.txt".into()], "x").await.unwrap_err().to_string();
        assert!(e.contains("Nothing was committed") && e.contains("the linter found a mistake"), "{e}");
        assert_eq!(status(&p).await.unwrap().unwrap().files, [Loose { path: "new.txt".into(), new: true }]);
        assert!(status(p.parent().unwrap()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn pushes_and_counts_what_is_left() {
        let (t, p) = repo().await;
        let far = t.path().join("far.git");
        git(t.path(), &["init", "-q", "--bare", "far.git"]).await.unwrap();
        git(&p, &["remote", "add", "origin", &far.to_string_lossy()]).await.unwrap();
        assert_eq!(status(&p).await.unwrap().unwrap().ahead, 1);
        push(&p, None).await.unwrap();
        let r = status(&p).await.unwrap().unwrap();
        assert_eq!((r.ahead, r.upstream.as_deref()), (0, Some("origin/main")));
        put(&p, "a.txt", "more\n");
        commit(&p, &["a.txt".into()], "More").await.unwrap();
        assert_eq!(status(&p).await.unwrap().unwrap().ahead, 1);
    }

    #[test]
    fn branch_names_are_plain() {
        assert_eq!(slug("[ui] Fix the \"login\" page, please! And more words"), "fix-the-login-page-please-and");
        assert_eq!(slug("日本語"), "work");
        assert_eq!(slug("../../etc"), "etc");
    }

    #[tokio::test]
    async fn a_copy_lives_merges_and_goes() {
        let (t, p) = repo().await;
        let dir = t.path().join("copies");
        put(&p, "a.txt", "one\ntwo\nmine, not committed\n");
        let (inside, c) = copy_add(&dir, &p.join("sub"), "Fix the clock").await.unwrap();
        assert_eq!(c.branch, "ghost/fix-the-clock");
        assert_eq!(std::fs::read_to_string(inside.join("b.txt")).unwrap(), "b\n");
        let root = PathBuf::from(&c.root);
        assert!(inside.ends_with("sub") && std::fs::read_to_string(root.join("a.txt")).unwrap().contains("three"), "it starts from the last commit");
        let c = Copy { of: p.to_string_lossy().into(), ..c };

        put(&root, "sub/b.txt", "better\n");
        assert_eq!(copy_state(&c).await.unwrap().uncommitted, 1);
        assert!(copy_merge(&c).await.unwrap_err().to_string().contains("Commit"));
        commit(&root, &["sub/b.txt".into()], "Better").await.unwrap();
        let s = copy_state(&c).await.unwrap();
        assert_eq!((s.uncommitted, s.ahead, s.target.as_deref()), (0, 1, Some("main")));
        assert!(copy_merge(&c).await.unwrap().conflicts.is_empty());
        assert_eq!(std::fs::read_to_string(p.join("sub/b.txt")).unwrap(), "better\n");
        assert!(std::fs::read_to_string(p.join("a.txt")).unwrap().contains("mine, not committed"));

        // The user's uncommitted work in a file the merge needs is safe.
        put(&root, "a.txt", "zero\none\ntwo\nthree\n");
        commit(&root, &["a.txt".into()], "Zero").await.unwrap();
        let e = copy_merge(&c).await.unwrap_err().to_string();
        assert!(e.contains("uncommitted changes in a.txt"), "{e}");
        // A conflict is reported, and the project stays as it was.
        put(&p, "a.txt", "ONE\ntwo\nthree\n");
        commit(&p, &["a.txt".into()], "Mine").await.unwrap();
        put(&root, "a.txt", "1\ntwo\nthree\n");
        commit(&root, &["a.txt".into()], "Theirs").await.unwrap();
        assert_eq!(copy_merge(&c).await.unwrap().conflicts, ["a.txt"]);
        let r = status(&p).await.unwrap().unwrap();
        assert!(r.busy.is_none() && r.files.is_empty());

        // A link to a folder elsewhere must not take that folder along.
        let far = t.path().join("precious");
        put(&far, "keep.txt", "k");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(root.join("link")).arg(&far).output().unwrap();
        assert!(made.status.success() && root.join("link/keep.txt").exists());
        copy_remove(&dir, &c).await.unwrap();
        assert!(!root.exists() && far.join("keep.txt").exists());
        // Its commits aren't in the project, so the branch stays.
        assert!(git(&p, &["rev-parse", "--verify", &c.branch]).await.is_ok());
        assert_eq!(git(&p, &["worktree", "list"]).await.unwrap().lines().count(), 1);

        let (_, d) = copy_add(&dir, &p, "Fix the clock").await.unwrap();
        assert_eq!(d.branch, "ghost/fix-the-clock-2");
        copy_remove(&dir, &d).await.unwrap();
        assert!(git(&p, &["rev-parse", "--verify", "-q", &d.branch]).await.is_err());
        assert!(copy_remove(&dir, &Copy { root: p.to_string_lossy().into(), ..d }).await.is_err() && p.exists());
    }

    /// Two agents, one shared version: what fits goes in as one commit each, what doesn't is left for its agent.
    #[tokio::test]
    async fn a_team_brings_its_work_together() {
        let (t, p) = repo().await;
        let copies = t.path().join("copies");
        let (lead, shared) = copy_add(&copies, &p, "Tide team").await.unwrap();
        let (mia, a) = copy_add(&copies, &lead, "Mia tide team").await.unwrap();
        let (leo, b) = copy_add(&copies, &lead, "Leo tide team").await.unwrap();
        assert_eq!(a.of, shared.root);

        put(&mia, "a.txt", "one\nmia\nthree\n");
        keep_all(&mia, "half").await.unwrap();
        put(&mia, "new/c.txt", "c\n");
        let first = keep_all(&mia, "rest").await.unwrap();
        put(&leo, "a.txt", "one\nleo\nthree\n");
        assert_eq!(new_files(&leo).await.0.len(), 0);
        put(&leo, "d.txt", "d\n");
        assert_eq!(new_files(&leo).await, (vec!["d.txt".to_string()], 2));
        let second = keep_all(&leo, "work").await.unwrap();
        assert_eq!(keep_all(&leo, "nothing new").await.unwrap(), second);

        assert_eq!(stat(&lead, "HEAD", &first).await, Stat { files: 2, added: 2, removed: 1 });
        let (list, patch) = changes(&lead, "HEAD", &first, &["new".into()]).await.unwrap();
        assert!(list.contains("new/c.txt") && !list.contains("a.txt") && patch.contains("+c"), "{list}{patch}");
        let before = head(&lead).await.unwrap();
        assert!(take(&lead, &first, "Mia's part").await.unwrap().commit.is_some());
        assert_eq!((between(&lead, &before, "HEAD").await, std::fs::read_to_string(lead.join("new/c.txt")).unwrap()), (1, "c\n".into()));

        // The same line on both sides: the shared version isn't touched.
        let now = head(&lead).await.unwrap();
        assert_eq!(take(&lead, &second, "Leo's part").await.unwrap().conflicts, ["a.txt"]);
        assert_eq!(head(&lead).await.unwrap(), now);
        assert!(status(&lead).await.unwrap().unwrap().files.is_empty());
        assert_eq!(catch_up(&leo, &now).await.unwrap(), ["a.txt"]);
        assert_eq!(still_marked(&leo).await, ["a.txt"]);
        put(&leo, "a.txt", "one\nmia and leo\nthree\n");
        assert!(still_marked(&leo).await.is_empty());
        let solved = keep_all(&leo, "both").await.unwrap();
        name_state(&leo, "team_x/2", &solved).await.unwrap();

        // Leo's folder goes, the work has a name.
        copy_remove(&copies, &b).await.unwrap();
        drop_branch(&p, &b.branch).await;
        assert!(take(&lead, "refs/ghost/team_x/2", "Leo's part").await.unwrap().commit.is_some());
        assert!(take(&lead, "refs/ghost/team_x/2", "Leo's part").await.unwrap().commit.is_none());
        drop_states(&p, "team_x").await;
        assert!(git(&p, &["for-each-ref", "refs/ghost"]).await.unwrap().is_empty());

        // The next task starts from what everybody has.
        go_to(&mia, &head(&lead).await.unwrap()).await.unwrap();
        assert_eq!(std::fs::read_to_string(mia.join("a.txt")).unwrap(), "one\nmia and leo\nthree\n");
        assert_eq!(copy_merge(&shared).await.unwrap(), Merged { into: "main".into(), conflicts: vec![] });
        assert_eq!((between(&p, &before, "HEAD").await, std::fs::read_to_string(p.join("d.txt")).unwrap()), (2, "d\n".into()));

        // A hook of the user that says no leaves the shared version as it was.
        let hooks = p.join(".git/hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        std::fs::write(hooks.join("pre-commit"), "#!/bin/sh\necho not like this\nexit 1\n").unwrap();
        put(&mia, "e.txt", "e\n");
        let third = keep_all(&mia, "more").await.unwrap();
        let e = take(&lead, &third, "More").await.unwrap_err().to_string();
        assert!(e.contains("not like this") && !lead.join("e.txt").exists(), "{e}");
        copy_remove(&copies, &a).await.unwrap();
    }
}
