//! Builds the system prompt: how to work here, the user's instructions, memory and the list of guides.

use crate::history::Meta;
use crate::util::{clip, home, run};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Ghost's own instructions, used when the home folder has none.
const CORE: &str = include_str!("../../../AGENTS.md");
const BUILT_IN: &[(&str, &str)] = &[
    ("debugging", include_str!("../../../.agents/skills/debugging/SKILL.md")),
    ("interface-design", include_str!("../../../.agents/skills/interface-design/SKILL.md")),
    ("graphic-design", include_str!("../../../.agents/skills/graphic-design/SKILL.md")),
    ("code-review", include_str!("../../../.agents/skills/code-review/SKILL.md")),
    ("git-and-prs", include_str!("../../../.agents/skills/git-and-prs/SKILL.md")),
    ("long-tasks", include_str!("../../../.agents/skills/long-tasks/SKILL.md")),
    ("research-and-writing", include_str!("../../../.agents/skills/research-and-writing/SKILL.md")),
];

const HARNESS: &str = "\
You are Ghost, an agent that works on the user's Windows computer for them: code, graphic design and everyday tasks. You run inside a desktop app. The user sees your messages as Markdown and each tool call as one line they can open. They also see your edits as a diff, your browser live, and your cursor in the window you're using.

# Tools in this app

- Call several tools in one message when they don't depend on each other. Reads and searches run at the same time.
- `read`, `grep` and `glob` are faster and clearer than doing the same through `shell`. Change files with `edit` and `write`, so the user gets a clean diff.
- `shell` runs PowerShell. Every call starts fresh in the project folder, so a `cd` or variable doesn't last. Use `background: true` for servers, watchers and anything that takes more than about a minute, such as full test runs and large builds, and `process` to read their output or stop them. You're told when such a command ends, even after you gave your answer. So don't wait for it: do the next part that doesn't depend on it, or end your message and say what is still running. When you have to wait for something, such as a line in a log, do it in one call: `until` with `shell`, or `wait` with `process`. The app looks for you, also inside a virtual machine through ssh, and answers the moment it's there. Don't look again and again yourself. Stop servers, virtual machines and other programs you started as soon as nobody needs them.
- Windows of programs you start open on a hidden screen of your own, so you can run and test whatever you build without getting in the user's way. You see them with `screen`: `apps` lists them, also a message box that a program waits behind. The clipboard is still the user's, so leave it alone. The user can watch the hidden screen but not click there. When they should use the program or see a page themselves, start it with `on_screen: true`. Do that too when a picture stays empty there, as with some 3D programs, and close it soon.
- `plan` shows the user your task list. Use it for work with more than about three steps, and update it as each one finishes. It isn't fixed: when the work turns out different or the user adds something, change the list right then, before you go on. For a goal that takes several lists, add `stages` with the whole road to it. Go through them at an even pace: get each one working and tested, then move on. Polish that nothing depends on goes to the end of the road, where the user can decide if they want it.
- `ask` is for a decision only the user can make. Offer clear options and put your recommendation first.
- `agent` hands a self-contained piece of work to a helper that starts without this conversation. Use it for broad searches or independent parts, several at once if useful. Its report comes back only to you.
- `skill` finds and loads guides from the list below. Load one before starting work it covers, and only the ones you need.
- `browser` is your own private browser, invisible to the user's desktop. Use it for every web page, including looking at pages you build. Open local files with a `file:///` address.
- `screen` works in one desktop app window: one on your hidden screen, or one of the user's that they have allowed, in the background, while they keep using the computer. You see only that window. Use it for apps without a command line or API.
- `remember` looks after your working notes, which you find at the end of these instructions. They are yours: keep them short and true. When the user corrects how you work, follow it right away, and note it if it will hold again. Note what took you effort to find out about a project, too. Change or remove a note as soon as it's wrong, outdated or in the way.
- For anything on GitHub, use `gh` in `shell`: `gh pr view`, `gh run view --log-failed`, `gh issue view`. It's signed in as the user, so reading is fine, but posting, merging or closing anything needs their request.
- Show a picture in your message with `![what it shows](path)`, for example a logo you made or a chart. Use it when the user should see something, not for every file.
- Pictures the user sends are also there as files. Their paths are in the message's <context>, so you can copy or edit them.
- A long conversation is no problem. When it's full, the app condenses it by itself and you go on with your notes, the task list and the user's words. Now and then you're told how full it is; don't guess. So never hurry, stop or leave something out because a conversation is long. What was condensed is still there: `recall` finds the exact messages when your notes lack a detail.
- Look at visual work before you call it finished: `browser` for HTML and SVG, `read` for image files.

Some calls need the user's approval. If they refuse one, take it as a decision: don't try to reach the same result another way. Ask, or go on with the rest.

Messages can end with a <context> block from the app, with the date, the current mode and the state of the project. It isn't written by the user. In plan mode you may look at anything but change nothing: finish with a concrete plan and stop.";

#[derive(Serialize, Clone, Debug)]
pub struct Skill {
    pub name: String,
    pub description: String,
    /// The folder it's in, or empty for a general guide.
    pub category: String,
    #[serde(skip)]
    pub body: String,
    pub path: String,
}

fn front(text: &str, key: &str) -> Option<String> {
    let rest = text.trim_start_matches('\u{feff}').strip_prefix("---")?;
    let head = &rest[..rest.find("\n---")?];
    let mut lines = head.lines();
    let first = lines.find_map(|l| l.strip_prefix(&format!("{key}:")))?.trim();
    // A long value may go on in indented lines, usually after a `>-` or `|`.
    let mut value = if first.starts_with(['>', '|']) { String::new() } else { first.to_string() };
    for l in lines.take_while(|l| l.trim().is_empty() || l.starts_with([' ', '\t'])) {
        value.push(' ');
        value.push_str(l.trim());
    }
    Some(value.trim().trim_matches(['"', '\'']).to_string())
}

/// The library that comes with the app: next to the program, or in the source folder while developing.
fn library() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("GHOST_SKILLS") {
        return Some(p.into());
    }
    std::env::current_exe().ok()?.ancestors().skip(1).take(5).map(|d| d.join("skills")).find(|d| d.join("INDEX.md").is_file())
}

/// Guides directly in `root`, and in category folders one level down.
fn scan(root: &Path, out: &mut Vec<Skill>) {
    let folders = |p: &Path| {
        let mut d: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|d| d.path()).filter(|d| d.is_dir()).collect();
        d.sort();
        d
    };
    let name_of = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_string();
    let mut add = |d: &Path, category: String| {
        let file = d.join("SKILL.md");
        let Ok(body) = std::fs::read_to_string(&file) else { return false };
        let name = front(&body, "name").filter(|n| !n.is_empty()).unwrap_or_else(|| name_of(d));
        if out.iter().all(|s| s.name != name) {
            out.push(Skill { description: front(&body, "description").unwrap_or_default(), name, category, path: file.to_string_lossy().into(), body });
        }
        true
    };
    for d in folders(root) {
        if !add(&d, String::new()) {
            for s in folders(&d) {
                add(&s, name_of(&d));
            }
        }
    }
}

/// Project guides win over personal ones, which win over the built-in set and the library.
pub fn skills(project: &Path) -> Vec<Skill> {
    let user = dirs::home_dir().unwrap_or_default();
    let mut out: Vec<Skill> = vec![];
    for base in [project, user.as_path()] {
        for sub in [".agents/skills", ".claude/skills", ".opencode/skills"] {
            scan(&base.join(sub), &mut out);
        }
    }
    scan(&home().join("skills"), &mut out);
    for (name, body) in BUILT_IN {
        if out.iter().all(|s| s.name != *name) {
            out.push(Skill { name: name.to_string(), description: front(body, "description").unwrap_or_default(), category: String::new(), body: body.to_string(), path: String::new() });
        }
    }
    if let Some(l) = library() {
        scan(&l, &mut out);
    }
    out
}

/// What the model always sees. Guides in categories appear by name only, so a large library costs a few hundred tokens.
/// With many guides outside categories, only the general ones and the project's own keep their description.
fn index(all: &[Skill], project: &Path) -> String {
    let own = |s: &Skill| Path::new(&s.path).starts_with(project);
    // What the user set up for another agent is there when it is looked for, but doesn't belong in every request.
    let foreign = |s: &Skill| !own(s) && Path::new(&s.path).components().any(|c| c.as_os_str() == ".claude" || c.as_os_str() == ".opencode");
    let more = all.iter().filter(|s| foreign(s)).count();
    let all: Vec<&Skill> = all.iter().filter(|s| !foreign(s)).collect();
    let loose: Vec<&Skill> = all.iter().copied().filter(|s| s.category.is_empty()).collect();
    let mut out = String::from("\n\n# Available guides\n\nLoad one with the `skill` tool and its `name`, when a task needs it.\n\n");
    let few_own = loose.iter().filter(|s| own(s)).count() <= 25;
    let (described, named): (Vec<&Skill>, Vec<&Skill>) = loose.iter().partition(|s| loose.len() <= 25 || BUILT_IN.iter().any(|b| b.0 == s.name) || few_own && own(s));
    for s in described {
        out.push_str(&format!("- `{}`: {}\n", s.name, clip(&s.description, 400)));
    }
    if !named.is_empty() {
        out.push_str(&format!("- others, which `search` describes: {}\n", named.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")));
    }
    if more > 0 {
        out.push_str(&format!("- {more} more that the user has for other apps. `search` finds them.\n"));
    }
    let categories: std::collections::BTreeSet<&str> = all.iter().map(|s| s.category.as_str()).filter(|c| !c.is_empty()).collect();
    if !categories.is_empty() {
        out.push_str("\nMore specific guides, by category. When one may fit, use `skill` with `search` or `category` to see what each is for, then load only what the task needs, usually one.\n\n");
        for c in categories {
            let names: Vec<&str> = all.iter().filter(|s| s.category == c).map(|s| s.name.as_str()).collect();
            out.push_str(&format!("- {c}: {}\n", names.join(", ")));
        }
    }
    out
}

/// Words that say nothing about the subject. "Use when" starts nearly every description.
const FILLER: &[&str] = &[
    "the", "and", "for", "with", "how", "to", "in", "of", "an", "is", "are", "be", "on", "it", "its", "my", "me", "we", "our", "you", "your", "this", "that", "or", "as", "at", "by", "from", "use", "using", "used", "when", "make", "making", "need", "want", "do", "does", "can",
    "should", "some", "any", "new", "good", "better", "work", "working", "get", "add",
];
const SHORT: &[(&str, &str)] = &[
    ("auth", "authentication"), ("auth", "login"), ("db", "database"), ("a11y", "accessibility"), ("js", "javascript"), ("ts", "typescript"), ("perf", "performance"), ("docs", "documentation"), ("doc", "documentation"), ("repo", "repository"), ("k8s", "kubernetes"), ("ui", "interface"), ("prs", "pull"), ("pr", "pull"), ("sql", "database"),
];

/// "queries" and "query", "styling" and "style", "colours" and "color" become the same.
fn stem(w: &str) -> String {
    let vowel = |s: &str| s.contains(['a', 'e', 'i', 'o', 'u', 'y']);
    let mut s = w.to_string();
    if s.len() > 4 && s.ends_with("ies") {
        s.replace_range(s.len() - 3.., "y");
    } else if s.len() > 4 && ["xes", "ches", "shes", "sses", "zes"].iter().any(|e| s.ends_with(e)) {
        s.truncate(s.len() - 2);
    } else if s.len() > 3 && s.ends_with('s') && !["ss", "us", "is"].iter().any(|e| s.ends_with(e)) {
        s.pop();
    }
    for e in ["ing", "ed"] {
        if s.strip_suffix(e).is_some_and(|r| r.len() >= 3 && vowel(r)) {
            s.truncate(s.len() - e.len());
            let b = s.as_bytes();
            if b[b.len() - 1] == b[b.len() - 2] && !b"lsz".contains(&b[b.len() - 1]) {
                s.pop();
            }
            break;
        }
    }
    if s.len() >= 5 && s.ends_with("our") {
        s.replace_range(s.len() - 3.., "or");
    }
    if s.len() >= 4 && s.ends_with('e') {
        s.pop();
    }
    s
}

/// 2 for the same word, 1 for a related one such as "animate" and "animation", 0 otherwise.
fn alike(a: &str, b: &str) -> usize {
    if a == b {
        return 2;
    }
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    let shared = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    let begins = shared == short.len() && (short.len() >= 5 || short.len() == 4 && long.len() <= 6);
    (begins || shared >= 5 && short.len() - shared <= 2 && long.len() - shared <= 3) as usize
}

/// The guides that fit some words best, at most eight.
pub fn find_skills<'a>(all: &'a [Skill], query: &str) -> Vec<&'a Skill> {
    let words = |s: &str| -> Vec<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1 && !FILLER.contains(w)).map(stem).collect() };
    let want: Vec<Vec<String>> = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 1 && !FILLER.contains(w))
        .map(|w| std::iter::once(w).chain(SHORT.iter().filter(|(s, _)| *s == w).map(|(_, l)| *l)).chain(SHORT.iter().filter(|(_, l)| *l == w).map(|(s, _)| *s)).map(stem).collect())
        .collect();
    let points: Vec<Vec<usize>> = all
        .iter()
        .map(|s| {
            let (name, about, group) = (words(&s.name), words(&s.description), words(&s.category));
            let best = |have: &[String], w: &[String]| w.iter().flat_map(|w| have.iter().map(move |h| alike(h, w))).max().unwrap_or(0);
            want.iter().map(|w| 4 * best(&name, w) + 2 * best(&about, w) + best(&group, w)).collect()
        })
        .collect();
    // A word few guides share, such as "express", says more than a common one such as "server".
    let rare: Vec<f64> = (0..want.len()).map(|i| (1.0 + all.len() as f64 / points.iter().filter(|p| p[i] > 0).count().max(1) as f64).ln()).collect();
    let mut hits: Vec<(f64, &Skill)> = points.iter().zip(all).map(|(p, s)| (p.iter().zip(&rare).map(|(&p, r)| p as f64 * r).sum(), s)).collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Far weaker than the best match means it only shares a word by chance.
    let top = hits.first().map_or(0.0, |h| h.0);
    hits.into_iter().take(8).filter(|h| h.0 > 0.0 && h.0 * 3.0 >= top).map(|h| h.1).collect()
}

#[derive(Serialize, Clone)]
pub struct Command {
    pub name: String,
    pub description: String,
    pub body: String,
}

/// Saved prompts from the folders other agents use, so existing ones keep working.
pub fn commands(project: &Path) -> Vec<Command> {
    let user = dirs::home_dir().unwrap_or_default();
    let mut out: Vec<Command> = vec![];
    for dir in [project.join(".agents/commands"), project.join(".claude/commands"), project.join(".opencode/command"), user.join(".agents/commands"), user.join(".claude/commands")] {
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = f.path();
            let (Some(stem), true) = (p.file_stem().map(|s| s.to_string_lossy().to_string()), p.extension().is_some_and(|e| e == "md")) else { continue };
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            let body = if text.starts_with("---") { text[3..].split_once("\n---").map_or(text.as_str(), |x| x.1).trim_start_matches('-').trim().to_string() } else { text.clone() };
            if out.iter().all(|c| c.name != stem) {
                out.push(Command { description: front(&text, "description").unwrap_or_else(|| clip(body.lines().next().unwrap_or(""), 80)), name: stem, body });
            }
        }
    }
    out
}

fn project_files(project: &Path) -> Vec<PathBuf> {
    // From the repository root down to the folder that is open.
    let mut chain: Vec<&Path> = vec![];
    for p in project.ancestors() {
        chain.push(p);
        if p.join(".git").exists() {
            break;
        }
    }
    if !chain.last().is_some_and(|p| p.join(".git").exists()) {
        chain = vec![project];
    }
    chain.reverse();
    chain.into_iter().filter_map(|d| ["AGENTS.md", "CLAUDE.md"].iter().map(|n| d.join(n)).find(|p| p.is_file())).collect()
}

pub fn memory_file(project: Option<&Path>) -> PathBuf {
    match project {
        None => home().join("memory.md"),
        Some(p) => {
            let name: String = p.to_string_lossy().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
            home().join("memory").join(format!("{name}.md"))
        }
    }
}

/// `home` is the folder the user chose. `copy` is set when `project` is a session's own working copy of it. `team` says what a member of a team does, and where.
pub fn system_prompt(project: &Path, home: &Path, copy: Option<&crate::git::Copy>, team: Option<&str>) -> String {
    let mut out = String::from(HARNESS);
    if let Some(t) = team {
        out.push_str(t);
    } else if let Some(c) = copy {
        out.push_str(&format!(
            "\n\n# You work in a separate copy\n\nThe project folder of this session is a Git worktree of {} on its own branch, `{}`, so your work and the user's don't get in each other's way. Work only in this copy, and change nothing in the original folder. It started from the last commit: files Git ignores, such as installed packages, build output and `.env`, aren't here, so install what you need. Something large that takes long to make again, such as a virtual machine or a data set, you may use where it is in the original folder, which commands find as `$env:GHOST_PROJECT`. Don't link folders of the original into this one. The user commits and merges in the app, so don't do that unless they ask.",
            c.of, c.branch
        ));
    }
    let own = dirs::home_dir().unwrap_or_default().join(".agents/AGENTS.md");
    let core = std::fs::read_to_string(own).unwrap_or_else(|_| CORE.to_string());
    out.push_str("\n\n");
    out.push_str(core.trim());

    out.push_str(&index(&skills(project), project));
    for f in project_files(project) {
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        if text.trim() != core.trim() && !text.trim().is_empty() {
            out.push_str(&format!("\n# Instructions of this project ({})\n\n{}\n", f.display(), clip(text.trim(), 40_000)));
        }
    }
    out.push_str(&crate::notes::section(home));
    out
}

/// Facts that change, sent with the newest message so the cached part stays the same.
pub async fn context(meta: &Meta, first: bool, note: &str) -> String {
    let project = Path::new(&meta.project);
    let mode = match meta.mode {
        crate::config::Mode::Plan => "plan (look, don't change anything; end with a plan)",
        crate::config::Mode::Ask => "ask (edits and commands need approval)",
        crate::config::Mode::Auto => "auto (work freely in the project; risky steps need approval)",
        crate::config::Mode::Full => "full access",
    };
    let mut out = format!("Date: {}\nMode: {mode}", chrono::Local::now().format("%A %d %B %Y, %H:%M"));
    let git = |args: &'static [&'static str]| async move { run("git", args, project, Duration::from_secs(5)).await.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string()) };
    let status = git(&["--no-optional-locks", "status", "--short", "--branch"]).await;
    if first {
        out.push_str(&format!("\nProject folder: {}", project.display()));
        out.push_str(&format!("\nFiles:\n{}", overview(project)));
    }
    match status {
        Some(s) => out.push_str(&format!("\nGit:\n{}", clip(&s, 1500))),
        None if first => out.push_str("\nGit: not a repository"),
        None => {}
    }
    if !note.is_empty() {
        out.push_str(&format!("\n{note}"));
    }
    out
}

/// The top two levels of the project. Enough to know where to look, short enough to always send.
fn overview(project: &Path) -> String {
    let mut lines = vec![];
    let walk = ignore::WalkBuilder::new(project).max_depth(Some(2)).hidden(true).require_git(false).sort_by_file_name(|a, b| a.cmp(b)).build();
    for e in walk.flatten().skip(1) {
        if lines.len() >= 90 {
            lines.push("  ...".into());
            break;
        }
        let dir = e.file_type().is_some_and(|t| t.is_dir());
        lines.push(format!("{}{}{}", "  ".repeat(e.depth()), e.file_name().to_string_lossy(), if dir { "/" } else { "" }));
    }
    if lines.is_empty() { "  (empty folder)".into() } else { lines.join("\n") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_guides_are_listed() {
        let t = tempfile::tempdir().unwrap();
        let s = skills(t.path());
        assert!(s.iter().any(|s| s.name == "debugging" && s.description.contains("cause")));
        assert!(system_prompt(t.path(), t.path(), None, None).contains("`graphic-design`"));
    }

    #[test]
    fn a_large_library_is_listed_by_name_only() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join(".agents/skills");
        for (c, n, d) in [("data", "postgres-slow-queries", "Find and fix slow PostgreSQL statements. Use when a page is slow."), ("data", "csv-cleaning", "Repair messy tables."), ("testing", "flaky-tests", "Make unreliable tests stable.")] {
            let d2 = root.join(c).join(n);
            std::fs::create_dir_all(&d2).unwrap();
            std::fs::write(d2.join("SKILL.md"), format!("---\nname: {n}\ndescription: {d}\n---\nBODY OF {n}")).unwrap();
        }
        let all = skills(t.path());
        let shown = system_prompt(t.path(), t.path(), None, None);
        assert!(shown.contains("- data: csv-cleaning, postgres-slow-queries"));
        assert!(!shown.contains("Repair messy tables") && !shown.contains("BODY OF"));
        assert_eq!(find_skills(&all, "slow query in postgres")[0].name, "postgres-slow-queries");
        assert_eq!(find_skills(&all, "test is flaky")[0].name, "flaky-tests");
        assert!(find_skills(&all, "zebra").is_empty());
    }

    #[test]
    fn search_tells_similar_words_apart() {
        let s = |n: &str, d: &str| Skill { name: n.into(), description: d.into(), category: "x".into(), body: String::new(), path: String::new() };
        let all = [s("logo-design", "Draw a mark for a brand."), s("structured-logging", "Write logs that can be searched. Use when an error leaves no trace."), s("login-flows", "Sign people in and out."), s("query-tuning", "Speed up a database."), s("motion", "Animations and colours that feel calm.")];
        let find = |q: &str| find_skills(&all, q).iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        assert_eq!(find("logo"), ["logo-design"]);
        assert_eq!(find("make me a logo"), ["logo-design"]);
        assert_eq!(find("log"), ["structured-logging"]);
        assert_eq!(find("logs"), ["structured-logging"]);
        assert_eq!(find("login"), ["login-flows"]);
        assert_eq!(find("slow queries")[0], "query-tuning");
        assert_eq!(find("db"), ["query-tuning"]);
        assert_eq!(find("animate"), ["motion"]);
        assert_eq!(find("color"), ["motion"]);
        assert!(find("use this when it is").is_empty());
        let mut many: Vec<Skill> = (0..9).map(|i| s(&format!("server-{i}"), "Run a server.")).collect();
        many.push(s("node-back-ends", "Build services with Express or Fastify."));
        assert_eq!(find_skills(&many, "express server")[0].name, "node-back-ends");
    }

    #[test]
    fn many_personal_guides_dont_hide_the_general_ones() {
        let t = tempfile::tempdir().unwrap();
        let s = |n: &str, path: String| Skill { name: n.into(), description: format!("About {n}."), category: String::new(), body: String::new(), path };
        let mut all: Vec<Skill> = (0..30).map(|i| s(&format!("cloud-{i}"), "C:/elsewhere/SKILL.md".into())).collect();
        all.push(s("house-style", t.path().join("SKILL.md").to_string_lossy().into()));
        all.push(s("debugging", String::new()));
        let shown = index(&all, t.path());
        assert!(shown.contains("- `debugging`: About debugging.") && shown.contains("- `house-style`: About house-style."));
        assert!(shown.contains("cloud-0, cloud-1,") && !shown.contains("About cloud-0."));
        all.push(s("made-for-another", "C:/Users/me/.claude/skills/made-for-another/SKILL.md".into()));
        let shown = index(&all, t.path());
        assert!(shown.contains("- 1 more that the user has for other apps") && !shown.contains("made-for-another"));
        assert_eq!(find_skills(&all, "made for another")[0].name, "made-for-another");
    }

    #[test]
    fn descriptions_over_several_lines_are_read_whole() {
        let folded = "---\r\nname: a\r\ndescription: >-\r\n  Find slow queries.\r\n\r\n  Use when a page is slow.\r\nversion: 1\r\n---\r\nbody";
        assert_eq!(front(folded, "description").unwrap(), "Find slow queries.  Use when a page is slow.");
        assert_eq!(front("---\ndescription: One line\n  and more.\nname: b\n---\n", "description").unwrap(), "One line and more.");
        assert_eq!(front("---\nname: \"b\"\ndescription: x\n---\n", "name").unwrap(), "b");
    }

    #[test]
    fn project_guides_win() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join(".agents/skills/debugging");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("SKILL.md"), "---\nname: debugging\ndescription: mine\n---\nbody").unwrap();
        assert_eq!(skills(t.path()).iter().find(|s| s.name == "debugging").unwrap().description, "mine");
    }
}
