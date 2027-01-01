//! A second pair of eyes for commits that go to the remote by themselves. Nobody else looks at them first, so a reader that
//! knows nothing of the conversation goes through the new lines and says what would break. Adapted from PullPatrol's reviewers.

use crate::git::{said, run, LONG};
use crate::util::clip;
use std::path::Path;
use std::time::Duration;

/// With fewer new lines than this a look isn't worth it yet. They wait for the next ones and are read together.
const FEW: usize = 20;
/// Characters of the changes that the reader gets at once. What doesn't fit is named, and it can open those files.
const ROOM: usize = 90_000;
/// The least time between two looks while somebody still works there. Without this every small commit would cost one.
pub const GAP: Duration = Duration::from_secs(20 * 60);
/// How long something serious keeps the commits here when nobody does anything about it.
pub const HOLD: Duration = Duration::from_secs(30 * 60);

pub const SYSTEM: &str = "\
You are the second reader of a software project. An agent wrote the commits below and they are about to be published. You know nothing else of its work, and that is the point: you see what it no longer sees.

# How to look

- Read the changes, then the code around them where it matters. `read` shows files, `grep` finds callers and similar code. The project folder is all you need.
- The files on disk can already be further along than these commits. If a problem is gone there, drop it.
- You have about 12 steps, and each costs time and money. Ask for several files in one step, and begin with what could do the most harm.
- Before you report something, try to prove yourself wrong. Follow the value to where it is used. Look whether a caller, a type or a test already takes care of it. Many suspicions end there, and that is a good result.
- Report only what you can show: the exact place, what goes in, and what goes wrong. Nothing about taste, style or missing comments, nothing a compiler would say, and nothing that was already like that before.
- You can't run anything, so never say that you tested something.

# Your answer

When you're done, write one line per finding, the worst first, five at most, in exactly this form:

SERIOUS path/to/file:line What goes in and what goes wrong, in one or two sentences.
NOTE path/to/file:line The same for something smaller.

SERIOUS is only for what loses or corrupts data, opens a hole, crashes in normal use, breaks the build, or makes the change not do what its commit says. If there is nothing, write only: NOTHING";

pub struct Batch {
    pub head: String,
    pub commits: usize,
    /// What the reader gets to see.
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub serious: bool,
    pub text: String,
}

fn code(path: &str) -> bool {
    let p = path.to_lowercase().replace('\\', "/");
    let name = p.rsplit('/').next().unwrap_or(&p);
    let ext = name.rsplit_once('.').map_or("", |x| x.1);
    let made = ["lock", "svg", "map", "snap", "csv", "txt", "md", "mdx", "rst", "po", "log"].contains(&ext) || name.contains(".min.") || ["package-lock.json", "pnpm-lock.yaml"].contains(&name);
    !made && !["node_modules/", "vendor/", "third_party/", "dist/", "target/"].iter().any(|d| p.starts_with(d) || p.contains(&format!("/{d}")))
}

pub async fn head(project: &Path) -> Option<String> {
    Some(said(run(project, &["rev-parse", "HEAD"], None, LONG).await.ok()?).ok()?.trim().to_string())
}

/// What nobody has read yet: everything after `read`, or what the remote doesn't have. None when there is too little of it.
pub async fn batch(project: &Path, read: Option<&str>) -> Option<Batch> {
    let git = |args: Vec<String>| async move { said(run(project, &args.iter().map(String::as_str).collect::<Vec<_>>(), None, LONG).await.ok()?).ok() };
    let own = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let head = head(project).await?;
    let known = match read {
        Some(r) if run(project, &["merge-base", "--is-ancestor", r, "HEAD"], None, LONG).await.is_ok_and(|x| x.ok) => Some(r.to_string()),
        _ => None,
    };
    let from = match known {
        Some(r) => r,
        // A branch the remote has never seen brings its whole history. That is not for a quick look.
        None => git(own(&["merge-base", "HEAD", "@{upstream}"])).await?.trim().to_string(),
    };
    if from == head {
        return None;
    }
    let range = format!("{from}..HEAD");
    // `numstat` says "-" for what isn't text.
    let stat = git(own(&["diff", "--numstat", "--no-renames", &range])).await?;
    let mut files: Vec<(usize, String)> = stat.lines().filter_map(|l| { let mut p = l.splitn(3, '\t'); Some((p.next()?.parse().ok()?, { p.next()?; p.next()?.to_string() })) }).filter(|(_, f): &(usize, String)| code(f)).collect();
    if files.iter().map(|f| f.0).sum::<usize>() < FEW {
        return None;
    }
    files.sort();
    let (mut diff, mut left) = (String::new(), vec![]);
    for (n, f) in &files {
        let d = git(own(&["diff", "-U10", "--no-color", "--no-ext-diff", "--no-renames", &range, "--", &format!(":(top,literal){f}")])).await.unwrap_or_default();
        if diff.len() + d.len() > ROOM {
            left.push(format!("{f} ({n} new lines)"));
        } else {
            diff.push_str(&d);
        }
    }
    let log = git(own(&["log", "--format=- %h %s", "-n", "60", &range])).await?;
    let more = if left.is_empty() { String::new() } else { format!("\n\nToo large to show here. Read what matters of them:\n{}", clip(&left.join("\n"), 3000)) };
    Some(Batch { head, commits: log.lines().count(), text: format!("The commits:\n{}\n\nWhat they change:\n\n{diff}{more}", clip(&log, 6000)) })
}

/// The findings in the answer. Models like to dress them up, so marks before the word don't count.
pub fn findings(answer: &str) -> Vec<Found> {
    answer.lines().filter_map(|l| {
        let l = l.trim_start_matches(|c: char| !c.is_alphabetic()).trim();
        let (serious, rest) = l.strip_prefix("SERIOUS").map(|r| (true, r)).or_else(|| l.strip_prefix("NOTE").map(|r| (false, r)))?;
        let text = rest.trim_start_matches(['*', ':', '-', ' ', '—']).trim();
        (text.len() > 12).then(|| Found { serious, text: clip(text, 700) })
    }).take(5).collect()
}

/// What the agent hears about it.
pub fn word(found: &[Found], commits: usize, held: bool) -> String {
    let list: Vec<String> = found.iter().map(|f| format!("- {}{}", if f.serious { "Serious: " } else { "" }, f.text)).collect();
    format!(
        "a second reader looked at your last {} and found:\n{}\nThese are suspicions, so check them in the code. Repair what is true when it suits your work, and leave what is wrong.{}",
        if commits == 1 { "commit".into() } else { format!("{commits} commits") },
        list.join("\n"),
        if held { " The app waits with the push for your next commit, for half an hour at most." } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn git(dir: &Path, args: &[&str]) -> String {
        said(run(dir, args, None, LONG).await.unwrap()).unwrap().trim().to_string()
    }

    #[test]
    fn reads_the_answer() {
        let a = "I looked at it.\n\n**SERIOUS** src/a.rs:12 An empty list goes in and the index panics.\n- NOTE: src/b.rs:3 The timer is never stopped.\nNOTE ok\nNOTHING";
        assert_eq!(findings(a), [Found { serious: true, text: "src/a.rs:12 An empty list goes in and the index panics.".into() }, Found { serious: false, text: "src/b.rs:3 The timer is never stopped.".into() }]);
        assert!(findings("NOTHING").is_empty());
        assert!(word(&findings(a), 1, true).contains("your last commit and found"));
    }

    #[tokio::test]
    async fn takes_what_nobody_has_read() {
        let t = tempfile::tempdir().unwrap();
        let (there, here) = (t.path().join("there.git"), t.path().join("here"));
        std::fs::create_dir_all(&here).unwrap();
        git(t.path(), &["init", "-q", "--bare", "-b", "main", &there.to_string_lossy()]).await;
        for a in [vec!["init", "-q", "-b", "main"], vec!["config", "user.name", "T"], vec!["config", "user.email", "t@example.com"], vec!["remote", "add", "origin", &there.to_string_lossy()]] {
            git(&here, &a).await;
        }
        let save = |name: &'static str, text: String, say: &'static str| { let here = here.clone(); async move { std::fs::write(here.join(name), text).unwrap(); git(&here, &["add", "-A"]).await; git(&here, &["commit", "-qm", say]).await; } };
        let lines = |n: usize| (0..n).map(|i| format!("let v{i} = {i};\n")).collect::<String>();
        save("a.rs", lines(5), "Start").await;
        assert!(batch(&here, None).await.is_none(), "no remote branch yet");
        git(&here, &["push", "-q", "-u", "origin", "main"]).await;
        save("b.rs", lines(8), "A few lines").await;
        save("README.md", lines(200), "Words").await;
        assert!(batch(&here, None).await.is_none(), "too little code");
        save("c.rs", lines(30), "More lines").await;
        let b = batch(&here, None).await.unwrap();
        assert!(b.commits == 3 && b.text.contains("A few lines") && b.text.contains("+let v29") && !b.text.contains("README.md"));
        // From there on only what is new, and something unknown counts like nothing.
        assert!(batch(&here, Some(&b.head)).await.is_none());
        assert_eq!(batch(&here, Some("0123456789")).await.unwrap().commits, 3);
        save("d.rs", lines(25), "And again").await;
        assert_eq!(batch(&here, Some(&b.head)).await.unwrap().commits, 1);
        save("e.rs", lines(20_000), "Much").await;
        assert!(batch(&here, Some(&b.head)).await.unwrap().text.contains("e.rs (20000 new lines)"));
    }
}
