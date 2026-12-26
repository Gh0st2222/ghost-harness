//! Pull requests, checks and issues on GitHub, through GitHub's own `gh`, which also keeps the sign-in.

use crate::git;
use crate::util::clip;
use anyhow::{bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

const QUICK: Duration = Duration::from_secs(30);
const LONG: Duration = Duration::from_secs(300);

async fn gh(dir: &Path, args: &[&str], input: Option<&str>, limit: Duration) -> anyhow::Result<String> {
    let exe = std::env::var("GHOST_GH").unwrap_or_else(|_| "gh".into());
    let mut cmd = tokio::process::Command::new(exe);
    cmd.args(args).current_dir(dir).env_remove("GHOST_API_KEY").env_remove("GH_FORCE_TTY");
    cmd.env("GH_PROMPT_DISABLED", "1").env("GH_NO_UPDATE_NOTIFIER", "1").env("NO_COLOR", "1").env("GIT_TERMINAL_PROMPT", "0").env("GH_PAGER", "cat");
    cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(crate::util::NO_WINDOW);
    let work = async {
        let mut child = cmd.spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound && dir.is_dir() { anyhow::anyhow!("not installed") } else { e.into() })?;
        if let (Some(mut pipe), Some(text)) = (child.stdin.take(), input) {
            pipe.write_all(text.as_bytes()).await?;
        }
        anyhow::Ok(child.wait_with_output().await?)
    };
    let o = tokio::time::timeout(limit, work).await.map_err(|_| anyhow::anyhow!("GitHub didn’t answer within {} seconds", limit.as_secs()))??;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if o.status.success() {
        return Ok(text(&o.stdout));
    }
    let said = text(&o.stderr);
    bail!("{}", clip(if said.is_empty() { "gh failed without saying why" } else { &said }, 900))
}

async fn ask(dir: &Path, args: &[&str]) -> anyhow::Result<Value> {
    Ok(serde_json::from_str(&gh(dir, args, None, QUICK).await?)?)
}

/// "owner/name" when an address leads to GitHub.
pub fn on_github(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let rest = match url.split_once("://") {
        Some((_, r)) => r.split_once('@').map_or(r, |x| x.1),
        None => url.split_once('@').map_or(url, |x| x.1),
    };
    let rest = rest.strip_prefix("github.com").or(rest.strip_prefix("ssh.github.com:443")).or(rest.strip_prefix("www.github.com"))?;
    let name = rest.strip_prefix(['/', ':'])?;
    (name.split('/').count() == 2 && name.split('/').all(|p| !p.is_empty())).then(|| name.to_string())
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Check {
    pub name: String,
    /// "ok", "bad", "run" or "skip".
    pub state: String,
    pub url: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Pull {
    pub number: u64,
    pub title: String,
    pub url: String,
    /// "open", "merged" or "closed".
    pub state: String,
    pub draft: bool,
    pub author: String,
    pub branch: String,
    pub base: String,
    /// "approved", "changes" or "waiting", if the project asks for reviews.
    pub review: String,
    pub conflicts: bool,
    pub comments: usize,
    pub checks: Vec<Check>,
    pub updated: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Issue {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub author: String,
    pub labels: Vec<String>,
    pub updated: String,
}

/// What the GitHub tab needs to know first.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Hub {
    pub installed: bool,
    /// The account `gh` is signed in with.
    pub user: Option<String>,
    /// "owner/name". None while the project isn't on GitHub.
    pub name: Option<String>,
    /// The project has a remote, on GitHub or elsewhere.
    pub remote: bool,
    pub branch: String,
    /// The branch that pull requests usually go into.
    pub base: String,
    pub private: bool,
    /// Whether it could be reached. Otherwise what GitHub said.
    pub trouble: Option<String>,
    /// The pull request of the current branch.
    pub here: Option<Pull>,
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn checks(v: &Value) -> Vec<Check> {
    let one = |c: &Value| {
        // A check run has a status and a conclusion, the older commit status only a state.
        let old = c["context"].is_string();
        let how = if old { text(&c["state"]) } else if c["status"] == "COMPLETED" { text(&c["conclusion"]) } else { "PENDING".into() };
        let state = match how.as_str() {
            "SUCCESS" => "ok",
            "PENDING" | "EXPECTED" | "" => "run",
            "NEUTRAL" | "SKIPPED" => "skip",
            _ => "bad",
        };
        let name = if old { text(&c["context"]) } else { [text(&c["workflowName"]), text(&c["name"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" / ") };
        Check { name, state: state.into(), url: text(if old { &c["targetUrl"] } else { &c["detailsUrl"] }) }
    };
    v.as_array().map(|l| l.iter().map(one).collect()).unwrap_or_default()
}

fn pull(v: &Value) -> Pull {
    Pull {
        number: v["number"].as_u64().unwrap_or(0),
        title: text(&v["title"]),
        url: text(&v["url"]),
        state: text(&v["state"]).to_lowercase(),
        draft: v["isDraft"] == true,
        author: text(&v["author"]["login"]),
        branch: text(&v["headRefName"]),
        base: text(&v["baseRefName"]),
        review: match v["reviewDecision"].as_str() { Some("APPROVED") => "approved", Some("CHANGES_REQUESTED") => "changes", Some("REVIEW_REQUIRED") => "waiting", _ => "" }.into(),
        conflicts: v["mergeable"] == "CONFLICTING",
        comments: v["comments"].as_array().map_or(0, Vec::len) + v["reviews"].as_array().map_or(0, |l| l.iter().filter(|r| r["state"] != "APPROVED" && r["state"] != "PENDING").count()),
        checks: checks(&v["statusCheckRollup"]),
        updated: text(&v["updatedAt"]),
    }
}

const HERE: &str = "number,title,url,state,isDraft,author,headRefName,baseRefName,reviewDecision,mergeable,comments,reviews,statusCheckRollup,updatedAt";

/// None when the folder isn't in a Git repository.
pub async fn state(project: &Path) -> anyhow::Result<Option<Hub>> {
    let Some(r) = git::status(project).await? else { return Ok(None) };
    let mut h = Hub { remote: r.remote.is_some(), branch: r.branch.clone().unwrap_or_default(), ..Default::default() };
    if let Some(remote) = &r.remote {
        h.name = git::remote_urls(project, remote).await.iter().find_map(|u| on_github(u));
    }
    match gh(project, &["auth", "status", "--hostname", "github.com"], None, QUICK).await {
        Err(e) if e.to_string() == "not installed" => return Ok(Some(h)),
        Err(e) => {
            h.installed = true;
            // Without a connection the sign-in can't be checked, which doesn't mean there is none.
            if !e.to_string().contains("not logged in") {
                h.user = Some(String::new());
                h.trouble = Some(e.to_string());
                return Ok(Some(h));
            }
        }
        Ok(said) => {
            h.installed = true;
            // "Logged in to github.com account NAME (keyring)"
            h.user = said.split_once(" account ").and_then(|(_, r)| r.split_whitespace().next()).map(String::from).or(Some(String::new()));
        }
    }
    let Some(name) = h.name.clone().filter(|_| h.user.is_some()) else { return Ok(Some(h)) };
    let view = ["repo", "view", name.as_str(), "--json", "nameWithOwner,defaultBranchRef,isPrivate"];
    let branch = r.branch.clone().unwrap_or_default();
    let mine = ["pr", "view", branch.as_str(), "--json", HERE];
    let (about, here) = tokio::join!(ask(project, &view), async {
        if branch.is_empty() { bail!("no branch") }
        ask(project, &mine).await
    });
    match about {
        Ok(v) => {
            h.base = text(&v["defaultBranchRef"]["name"]);
            h.private = v["isPrivate"] == true;
        }
        Err(e) => h.trouble = Some(e.to_string()),
    }
    // An old one that was merged from a branch of the same name says nothing about the work now.
    h.here = here.ok().map(|v| pull(&v)).filter(|p| p.state == "open" || (branch != h.base && r.ahead == 0));
    Ok(Some(h))
}

/// Open pull requests and issues, the ones that changed last first.
pub async fn lists(project: &Path) -> anyhow::Result<(Vec<Pull>, Vec<Issue>)> {
    let pulls = ["pr", "list", "--limit", "30", "--json", "number,title,url,state,isDraft,author,headRefName,baseRefName,reviewDecision,updatedAt"];
    let issues = ["issue", "list", "--limit", "50", "--json", "number,title,url,author,labels,updatedAt"];
    let (p, i) = tokio::join!(ask(project, &pulls), ask(project, &issues));
    let p = p?.as_array().map(|l| l.iter().map(pull).collect()).unwrap_or_default();
    // A repository can have its issues turned off, which is an error for gh.
    let i = i.ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let issue = |v: &Value| Issue {
        number: v["number"].as_u64().unwrap_or(0),
        title: text(&v["title"]),
        url: text(&v["url"]),
        author: text(&v["author"]["login"]),
        labels: v["labels"].as_array().map(|l| l.iter().map(|x| text(&x["name"])).collect()).unwrap_or_default(),
        updated: text(&v["updatedAt"]),
    };
    Ok((p, i.iter().map(issue).collect()))
}

/// Pushes the branch if needed and opens a pull request for it. Returns its page.
pub async fn create(project: &Path, title: &str, body: &str, base: &str, draft: bool) -> anyhow::Result<String> {
    let title = title.trim();
    ensure!(!title.is_empty(), "Write a title first.");
    let r = git::status(project).await?.unwrap_or_default();
    let Some(branch) = r.branch else { bail!("No branch is checked out here.") };
    ensure!(branch != base, "The work is on {base} itself. A pull request needs a branch of its own.");
    if r.ahead > 0 || r.upstream.is_none() {
        git::push(project, Some(&branch)).await?;
    }
    let mut args = vec!["pr", "create", "--title", title, "--body-file", "-", "--base", base, "--head", &branch];
    if draft {
        args.push("--draft");
    }
    let said = gh(project, &args, Some(body), LONG).await?;
    Ok(said.split_whitespace().rev().find(|w| w.starts_with("https://")).unwrap_or(&said).to_string())
}

/// Puts a project on GitHub that has no remote yet, and pushes it.
pub async fn publish(project: &Path, name: &str, private: bool) -> anyhow::Result<String> {
    let name = name.trim();
    ensure!(!name.is_empty() && name.split('/').count() <= 2 && name.split('/').all(|p| !p.is_empty() && !p.starts_with('-') && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))), "A name on GitHub has only letters, digits, dots, hyphens and underscores.");
    let r = git::status(project).await?.unwrap_or_default();
    ensure!(r.commits, "Commit something first. There is nothing to publish yet.");
    ensure!(r.remote.is_none(), "This project already has a remote.");
    git::ready(&r)?;
    let said = gh(project, &["repo", "create", name, if private { "--private" } else { "--public" }, "--source", ".", "--remote", "origin", "--push"], None, LONG).await?;
    Ok(said.split_whitespace().find(|w| w.starts_with("https://")).unwrap_or(&said).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn addresses() {
        for url in ["https://github.com/ann/tide-clock.git", "git@github.com:ann/tide-clock.git", "https://x-token@github.com/ann/tide-clock/", "ssh://git@github.com/ann/tide-clock", "ssh://git@ssh.github.com:443/ann/tide-clock.git"] {
            assert_eq!(on_github(url).as_deref(), Some("ann/tide-clock"), "{url}");
        }
        for url in ["https://gitlab.com/ann/tide-clock", "https://github.com.example.org/a/b", "https://github.com/ann", "D:/far.git", ""] {
            assert_eq!(on_github(url), None, "{url}");
        }
    }

    #[test]
    fn reads_a_pull_request() {
        let p = pull(&json!({"number": 7, "title": "T", "state": "OPEN", "isDraft": true, "mergeable": "CONFLICTING", "reviewDecision": "CHANGES_REQUESTED",
            "comments": [{}], "reviews": [{"state": "APPROVED"}, {"state": "CHANGES_REQUESTED"}],
            "statusCheckRollup": [
                {"__typename": "CheckRun", "name": "test", "workflowName": "CI", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "u"},
                {"name": "lint", "status": "IN_PROGRESS", "conclusion": ""},
                {"name": "docs", "status": "COMPLETED", "conclusion": "SKIPPED"},
                {"context": "deploy", "state": "SUCCESS", "targetUrl": "v"}]}));
        assert_eq!((p.state.as_str(), p.review.as_str(), p.conflicts, p.comments, p.draft), ("open", "changes", true, 2, true));
        let c: Vec<_> = p.checks.iter().map(|c| (c.name.as_str(), c.state.as_str())).collect();
        assert_eq!(c, [("CI / test", "bad"), ("lint", "run"), ("docs", "skip"), ("deploy", "ok")]);
    }

    /// Asks the real GitHub about a real project, without changing anything: GHOST_PROJECT=<folder> cargo test -- --ignored asks_github
    #[tokio::test]
    #[ignore]
    async fn asks_github() {
        let p = std::path::PathBuf::from(std::env::var("GHOST_PROJECT").unwrap());
        println!("{:#?}", state(&p).await.unwrap());
        let (pulls, issues) = lists(&p).await.unwrap();
        println!("{} pull requests, {} issues", pulls.len(), issues.len());
    }

    #[tokio::test]
    async fn refuses_odd_names() {
        for name in ["", "--public", "a b", "a/b/c", "a/", "ä"] {
            assert!(publish(Path::new("."), name, true).await.unwrap_err().to_string().contains("name on GitHub"), "{name}");
        }
    }
}
