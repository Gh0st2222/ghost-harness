//! Commits that go to the remote by themselves, in projects where the user switched that on. Nobody looks at them first, so this never overwrites anything there, and it holds back what looks like a password or a key.

use crate::git::{self, run, said, LONG};
use crate::perm;
use crate::util::clip;
use regex::Regex;
use serde::Serialize;
use std::path::Path;
use std::sync::LazyLock;

/// What the agent has to know about such a project.
pub const NOTE: &str = "The user switched on auto-push for this project. So commit finished and checked work yourself, in small commits, without asking. The app pushes every commit of the branch that is checked out in the project folder by itself, so don't push. Before larger changes go out, a second reader may look at them and tell you what it found. Don't rewrite commits that may be pushed already, and keep passwords, keys and large build output out of them.";

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct State {
    pub project: String,
    pub busy: bool,
    /// When something was last pushed, and how many commits that were.
    pub at: i64,
    pub sent: u32,
    pub error: String,
    /// Who can put it right: "later" for nobody, "agent" or "user".
    pub who: String,
    /// How many commits a second reader looks at right now.
    pub reading: u32,
    /// When the commits that wait go out at the latest.
    pub next: i64,
}

/// Why nothing was pushed.
#[derive(Debug, Clone, PartialEq)]
pub enum Held {
    /// It goes away by itself, like a missing connection.
    Later(String),
    /// The agent can solve it.
    Agent(String),
    User(String),
}

impl Held {
    pub fn parts(self) -> (String, &'static str) {
        match self {
            Held::Later(s) => (s, "later"),
            Held::Agent(s) => (s, "agent"),
            Held::User(s) => (s, "user"),
        }
    }
}

/// Keys with a form of their own. Git gets it too, so it has only what POSIX knows.
const KEYS: &str = r"BEGIN [A-Z ]*PRIVATE KEY|gh[opsur]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{60}|glpat-[A-Za-z0-9_-]{20}|(AKIA|ASIA)[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|xox[abprs]-[0-9A-Za-z-]{20}|sk_live_[0-9A-Za-z]{20}|sk-[A-Za-z0-9_-]{40}";

/// The first thing in the commits to be pushed that shouldn't leave this computer.
async fn leak(project: &Path, remote: &str) -> anyhow::Result<Option<String>> {
    static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(KEYS).unwrap());
    let not = format!("--remotes={remote}");
    let log = |more: Vec<&'static str>| {
        let args: Vec<String> = ["log", "--format=%x01%h", "--name-only", "--diff-filter=AM"].into_iter().chain(more).chain(["HEAD", "--not"]).map(String::from).chain([not.clone(), "--".into()]).collect();
        async move { said(run(project, &args.iter().map(String::as_str).collect::<Vec<_>>(), None, LONG).await?) }
    };
    // Each line that isn't a commit is one of its files.
    let files = |out: String| {
        let mut commit = String::new();
        let mut all = vec![];
        for l in out.lines().filter(|l| !l.is_empty()) {
            match l.strip_prefix('\u{1}') {
                Some(c) => commit = c.into(),
                None => all.push((commit.clone(), l.to_string())),
            }
        }
        all
    };
    let (names, hits) = tokio::join!(log(vec![]), log(vec!["-G", KEYS]));
    if let Some((c, f)) = files(names?).into_iter().find(|(_, f)| perm::is_secret(f)) {
        return Ok(Some(format!("commit {c} has the file {f}, which usually holds passwords or keys")));
    }
    for (c, f) in files(hits?) {
        let diff = said(run(project, &["show", "--format=", "-U0", "--no-color", "--no-ext-diff", &c, "--", &format!(":(top,literal){f}")], None, LONG).await?)?;
        // Git also names commits that take such a line out.
        if diff.lines().any(|l| l.starts_with('+') && KEY.is_match(l)) {
            return Ok(Some(format!("commit {c} has something in {f} that looks like a key")));
        }
    }
    Ok(None)
}

/// Pushes the branch that is checked out. Returns how many commits went out.
pub async fn send(project: &Path) -> Result<u32, Held> {
    let later = |e: anyhow::Error| Held::Later(e.to_string());
    let Some(r) = git::status(project).await.map_err(later)? else { return Err(Held::User("This folder is no longer in a Git repository.".into())) };
    git::ready(&r).map_err(later)?;
    let (Some(branch), Some(remote)) = (r.branch, r.remote) else { return Err(Held::User("This project has no remote any more.".into())) };
    if r.ahead == 0 {
        return Ok(0);
    }
    if let Some(what) = leak(project, &remote).await.map_err(later)? {
        return Err(Held::Agent(format!("Nothing was pushed, because {what}. It has to leave every commit that isn’t pushed yet. If it’s harmless, it can be pushed by hand, with the button in the app.")));
    }
    // Nobody may be there to sign in, so no window opens for that.
    let mut args = vec!["-c", "credential.interactive=false", "push"];
    if r.upstream.is_none() {
        args.extend(["-u", &remote, &branch]);
    }
    let done = run(project, &args, None, LONG).await.map_err(later)?;
    if done.ok {
        return Ok(r.ahead);
    }
    Err(why(&done.err, r.upstream.as_deref().unwrap_or(&remote)))
}

fn why(err: &str, to: &str) -> Held {
    let has = |all: &[&str]| all.iter().any(|s| err.contains(s));
    let word = || clip(err.lines().map(str::trim).find(|l| l.starts_with("fatal:") || l.starts_with("error:") || l.contains("error: ")).unwrap_or(err.trim()), 300);
    if has(&["fetch first", "non-fast-forward"]) {
        Held::Agent(format!("{to} has commits that aren’t here. They have to be fetched and merged first."))
    } else if has(&["GH001", "exceeds GitHub's file size limit"]) {
        Held::Agent("A file is larger than GitHub allows. It has to leave every commit that isn’t pushed yet.".into())
    } else if has(&["GH013", "GH006", "protected branch", "push protection"]) {
        Held::User(format!("GitHub refused it because of a rule of the repository. {}", word()))
    } else if has(&["Could not resolve host", "Failed to connect", "Connection", "timed out", "unexpected disconnect", "The requested URL returned error: 5"]) {
        Held::Later(format!("{to} can’t be reached right now."))
    } else if has(&["could not read Username", "could not read Password", "Authentication failed", "interactivity has been disabled", "Permission denied", "error: 401", "error: 403", "not found"]) {
        Held::User(format!("{to} didn’t accept your sign-in. Push once with the button, which lets you sign in."))
    } else {
        Held::User(word())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn git(dir: &Path, args: &[&str]) -> String {
        said(run(dir, args, None, LONG).await.unwrap()).unwrap().trim().to_string()
    }

    /// A project with one commit, and an empty repository as its remote.
    async fn both() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let (p, far) = (t.path().join("p"), t.path().join("far.git"));
        std::fs::create_dir(&p).unwrap();
        git(t.path(), &["init", "-q", "--bare", "-b", "main", "far.git"]).await;
        git(&p, &["init", "-q", "-b", "main"]).await;
        for (k, v) in [("user.name", "Test"), ("user.email", "test@example.invalid"), ("core.autocrlf", "false"), ("commit.gpgsign", "false")] {
            git(&p, &["config", k, v]).await;
        }
        git(&p, &["remote", "add", "origin", &far.to_string_lossy()]).await;
        put(&p, "a.txt", "a\n").await;
        (t, p, far)
    }

    async fn put(p: &Path, name: &str, text: &str) {
        std::fs::write(p.join(name), text).unwrap();
        git(p, &["add", "-f", name]).await;
        git(p, &["commit", "-qm", &format!("Write {name}")]).await;
    }

    #[tokio::test]
    async fn sends_the_branch_that_is_checked_out() {
        let (_t, p, far) = both().await;
        assert_eq!(send(&p).await, Ok(1));
        assert_eq!(send(&p).await, Ok(0));
        put(&p, "b.txt", "b\n").await;
        put(&p, "c.txt", "c\n").await;
        std::fs::write(p.join("half.txt"), "half").unwrap();
        assert_eq!(send(&p).await, Ok(2));
        assert_eq!(git(&far, &["ls-tree", "--name-only", "main"]).await, "a.txt\nb.txt\nc.txt");
        git(&p, &["switch", "-q", "-c", "tide"]).await;
        put(&p, "d.txt", "d\n").await;
        assert_eq!(send(&p).await, Ok(1));
        assert_eq!(git(&far, &["rev-list", "--count", "tide"]).await, "4");
        git(&p, &["checkout", "-q", "--detach"]).await;
        assert!(matches!(send(&p).await, Err(Held::Later(_))));
    }

    #[tokio::test]
    async fn never_overwrites_the_remote() {
        let (t, p, far) = both().await;
        send(&p).await.unwrap();
        git(t.path(), &["clone", "-q", "far.git", "o"]).await;
        let o = t.path().join("o");
        git(&o, &["config", "user.name", "Ann"]).await;
        git(&o, &["config", "user.email", "ann@example.invalid"]).await;
        put(&o, "ann.txt", "x\n").await;
        git(&o, &["push", "-q"]).await;
        put(&p, "b.txt", "b\n").await;
        let Err(Held::Agent(why)) = send(&p).await else { panic!() };
        assert!(why.contains("origin/main has commits that aren’t here"), "{why}");
        assert_eq!(git(&far, &["log", "-1", "--format=%s", "main"]).await, "Write ann.txt");
        // After a merge it goes on by itself.
        git(&p, &["pull", "-q", "--no-rebase", "--no-edit"]).await;
        assert_eq!(send(&p).await, Ok(2));
    }

    #[tokio::test]
    async fn keeps_secrets_here() {
        let (_t, p, far) = both().await;
        send(&p).await.unwrap();
        put(&p, ".env.example", "KEY=\n").await;
        assert_eq!(send(&p).await, Ok(1));
        put(&p, ".env", "KEY=x\n").await;
        let Err(Held::Agent(why)) = send(&p).await else { panic!() };
        assert!(why.contains("has the file .env,"), "{why}");
        // Taking it out in a later commit isn't enough.
        git(&p, &["rm", "-q", ".env"]).await;
        git(&p, &["commit", "-qm", "Remove it"]).await;
        assert!(matches!(send(&p).await, Err(Held::Agent(_))));
        git(&p, &["reset", "-q", "--hard", "HEAD~2"]).await;
        let key = format!("ghp_{}", "a1B2".repeat(9));
        put(&p, "run é.ps1", &format!("$t = '{key}'\n")).await;
        let Err(Held::Agent(why)) = send(&p).await else { panic!() };
        assert!(why.contains("run é.ps1 that looks like a key") && !why.contains(&key), "{why}");
        assert_eq!(git(&far, &["rev-list", "--count", "main"]).await, "2");
        // The user pushed it knowingly. Taking it out again is fine.
        git(&p, &["push", "-q"]).await;
        put(&p, "run é.ps1", "$t = $env:TOKEN\n").await;
        assert_eq!(send(&p).await, Ok(1));
    }

    #[test]
    fn says_who_can_help() {
        for (err, who) in [
            (" ! [rejected] main -> main (fetch first)", "agent"),
            ("remote: error: GH001: Large files detected.", "agent"),
            ("fatal: unable to access 'https://github.com/a/b.git/': Could not resolve host: github.com", "later"),
            ("fatal: could not read Username for 'https://github.com': terminal prompts disabled", "user"),
            ("remote: error: GH006: Protected branch update failed", "user"),
            ("error: something else", "user"),
        ] {
            assert_eq!(why(err, "origin/main").parts().1, who, "{err}");
        }
        assert_eq!(why("x\nerror: failed to push some refs", "o").parts().0, "error: failed to push some refs");
    }
}
