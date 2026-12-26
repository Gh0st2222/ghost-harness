//! What stays open when a conversation is condensed: the parts of files the agent works on, as they are now.
//! Without them it spends its first minutes reading again what it just had. It names the parts itself, because only it knows
//! what comes next, and what it used last fills the rest.

use crate::history::Entry;
use crate::perm;
use crate::util::{clip, is_inside, resolve, show};
use regex::Regex;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The heading under which the agent names the parts.
const HEADING: &str = "## Keep open";
/// About how many characters a line of code has, to say the room in lines.
const LINE: usize = 45;
/// The most lines of one part that nobody asked for.
const LONGEST: usize = 400;

/// One place where a file was changed: `old` lines from `at` became `new` lines from `now`.
#[derive(Clone, Copy, Debug)]
struct Hunk {
    at: usize,
    old: usize,
    now: usize,
    new: usize,
}

enum What {
    Read(usize, usize),
    Edit(Vec<Hunk>),
}

struct Use {
    path: PathBuf,
    what: What,
}

type Part = (PathBuf, usize, usize);

/// Characters of files that may stay, for a conversation that is condensed at `limit` tokens.
pub fn room(limit: u64) -> usize {
    (limit as usize * 2 / 5).min(120_000)
}

/// What the agent is asked for, together with its notes.
pub fn ask(room: usize) -> String {
    format!(
        "{HEADING}\nThe parts of files you need for the next steps. The app puts their current content below your notes, so you don't have to read them again. One part per line with the newest line numbers you saw, the most important first, such as `- src/main.rs 120-260`. About {} lines fit in all. Name what you will change or look up next, not what you're done with.",
        room / LINE
    )
}

/// The notes without the list of parts, and that list.
pub fn split(reply: &str) -> (String, &str) {
    let Some(at) = reply.find(HEADING) else { return (reply.trim().into(), "") };
    let rest = &reply[at + HEADING.len()..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    (format!("{}\n{}", reply[..at].trim(), &rest[end..]).trim().into(), &rest[..end])
}

fn number(m: Option<regex::Match>, or: usize) -> usize {
    m.and_then(|m| m.as_str().parse().ok()).unwrap_or(or)
}

fn hunks(patch: &str) -> Vec<Hunk> {
    static HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@").unwrap());
    HEAD.captures_iter(patch)
        .map(|c| {
            let (old, new) = (number(c.get(2), 1), number(c.get(4), 1));
            // An empty side names the line before it.
            Hunk { at: number(c.get(1), 1) + (old == 0) as usize, old, now: number(c.get(3), 1) + (new == 0) as usize, new }
        })
        .collect()
}

/// Every look at a file and every change to one since the last time.
fn uses(entries: &[Entry], project: &Path) -> Vec<Use> {
    let from = entries.iter().rposition(|e| matches!(e, Entry::Summary { .. })).unwrap_or(0);
    let mut paths: HashMap<&str, PathBuf> = HashMap::new();
    let mut out = vec![];
    for e in &entries[from..] {
        match e {
            Entry::Assistant { calls, .. } => {
                for c in calls.iter().filter(|c| matches!(c.name.as_str(), "read" | "edit" | "write")) {
                    if let Some(p) = crate::util::parse_args(&c.args).ok().as_ref().and_then(|a| a["path"].as_str()) {
                        paths.insert(&c.id, resolve(project, p));
                    }
                }
            }
            Entry::Tool { call_id, name, ok: true, output, view, .. } => {
                let Some(path) = paths.get(call_id.as_str()).cloned() else { continue };
                if name == "read" {
                    let mut lines = output.lines().filter_map(|l| l.split_once('\t')?.0.parse::<usize>().ok());
                    if let Some(a) = lines.next() {
                        out.push(Use { path, what: What::Read(a, lines.last().unwrap_or(a)) });
                    }
                } else if let Some(p) = view["patch"].as_str() {
                    out.push(Use { path, what: What::Edit(hunks(p)) });
                }
            }
            _ => {}
        }
    }
    out
}

/// Where a line is after a change.
fn moved(line: usize, hunks: &[Hunk]) -> usize {
    let mut shift = 0i64;
    for h in hunks.iter().take_while(|h| h.at <= line) {
        if line < h.at + h.old {
            return h.now + (line - h.at).min(h.new.saturating_sub(1));
        }
        shift += h.new as i64 - h.old as i64;
    }
    (line as i64 + shift).max(1) as usize
}

/// Where lines are now that had these numbers after the use with this index.
fn now(uses: &[Use], at: usize, (a, b): (usize, usize)) -> (usize, usize) {
    uses[at + 1..].iter().filter(|u| u.path == uses[at].path).fold((a, b), |(a, b), u| match &u.what {
        What::Edit(h) => (moved(a, h), moved(b, h)),
        What::Read(..) => (a, b),
    })
}

/// The parts the agent named. A file without numbers counts from its top.
fn named(list: &str, uses: &[Use], project: &Path) -> Vec<Part> {
    static RANGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[\s:,(])L?(\d+)\s*(?:-|–|to)\s*L?(\d+)").unwrap());
    let mut out = vec![];
    for l in list.lines() {
        let l = l.trim().trim_start_matches(['-', '*']).trim();
        let first = RANGE.find(l).map_or(l.len(), |m| m.start());
        let head = l[..first].trim();
        let quoted = head.split('`').nth(1).unwrap_or("");
        let plain = head.trim_end_matches("lines").trim().trim_end_matches([':', ',', '(']).trim();
        let Some(path) = [quoted, plain, plain.split_whitespace().next().unwrap_or("")].iter().filter(|p| !p.is_empty()).map(|p| resolve(project, p)).find(|p| p.is_file()) else { continue };
        // Anything else would be a way around the question that reading it asks.
        if !is_inside(&path, project) && !uses.iter().any(|u| u.path == path) {
            continue;
        }
        let mut any = false;
        for c in RANGE.captures_iter(l) {
            let (a, b) = (number(c.get(1), 1), number(c.get(2), 1));
            // The numbers are from its last look there, and the file may have changed since.
            let seen = uses.iter().rposition(|u| u.path == path && matches!(u.what, What::Read(x, y) if x <= a && a <= y));
            let (a, b) = seen.map_or((a, b), |i| now(uses, i, (a, b)));
            out.push((path.clone(), a.saturating_sub(8).max(1), b.max(a) + 8));
            any = true;
        }
        if !any {
            out.push((path, 1, LONGEST));
        }
    }
    out
}

/// What it used last, newest first.
fn recent(uses: &[Use]) -> Vec<Part> {
    let mut out = vec![];
    for (i, u) in uses.iter().enumerate().rev() {
        let places = match &u.what {
            What::Read(a, b) => vec![(*a, *b)],
            What::Edit(h) => h.iter().map(|h| (h.now, h.now + h.new)).collect(),
        };
        for (a, b) in places {
            let (a, b) = now(uses, i, (a, b));
            out.push((u.path.clone(), a.saturating_sub(5).max(1), b.min(a + LONGEST) + 5));
        }
    }
    out
}

fn lines_of(path: &Path) -> Option<Vec<String>> {
    if perm::is_secret(&path.to_string_lossy()) || std::fs::metadata(path).ok()?.len() > 5_000_000 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.iter().take(8000).any(|b| *b == 0) {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').lines().map(|l| clip(l, 1500)).collect())
}

/// The text to put below the notes, and the files in it. `list` is what the agent named.
pub fn open(entries: &[Entry], project: &Path, list: &str, room: usize) -> (String, Vec<String>) {
    let uses = uses(entries, project);
    let mut files: HashMap<PathBuf, Option<Vec<String>>> = HashMap::new();
    let mut chosen: Vec<(PathBuf, BTreeSet<usize>)> = vec![];
    let mut used = 0;
    // What it didn't ask for gets at most half, and nothing when its own list is long enough.
    for (parts, room) in [(named(list, &uses, project), room), (recent(&uses), room / 2)] {
        'all: for (path, a, b) in parts {
            let Some(text) = files.entry(path.clone()).or_insert_with(|| lines_of(&path)) else { continue };
            for n in a..=b.min(text.len()) {
                let i = chosen.iter().position(|c| c.0 == path);
                if i.is_some_and(|i| chosen[i].1.contains(&n)) {
                    continue;
                }
                let cost = text[n - 1].len() + 6;
                if used + cost > room {
                    break 'all;
                }
                used += cost;
                match i {
                    Some(i) => chosen[i].1.insert(n),
                    None => {
                        chosen.push((path.clone(), BTreeSet::from([n])));
                        true
                    }
                };
            }
        }
    }
    if chosen.is_empty() {
        return Default::default();
    }
    let mut out = String::from("## Files you have open\n\nThese parts are shown as they are right now, so go on working with them without reading them again. Lines left out are marked with \"...\".\n");
    for (path, lines) in &chosen {
        let text = files[path].as_deref().unwrap_or_default();
        out.push_str(&format!("\n### {} ({} lines in all)\n\n", show(path, project), text.len()));
        let mut last = 0;
        for n in lines {
            if *n != last + 1 {
                out.push_str("...\n");
            }
            out.push_str(&format!("{n}\t{}\n", text[n - 1]));
            last = *n;
        }
        if last < text.len() {
            out.push_str("...\n");
        }
    }
    (out, chosen.iter().map(|c| show(&c.0, project)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{ToolCall, Usage};
    use serde_json::{json, Value};

    fn step(n: usize, name: &str, path: &str, output: String, view: Value) -> [Entry; 2] {
        let c = ToolCall { id: format!("c{n}"), name: name.into(), args: json!({"path": path}).to_string() };
        [
            Entry::Assistant { id: format!("a{n}"), ts: 0, reasoning: String::new(), text: String::new(), calls: vec![c], usage: Usage::default(), stopped: false, think_ms: 0, native: None },
            Entry::Tool { id: format!("t{n}"), ts: 0, call_id: format!("c{n}"), name: name.into(), ok: true, output, images: vec![], view, ms: 0 },
        ]
    }
    fn look(n: usize, path: &str, a: usize, b: usize) -> [Entry; 2] {
        step(n, "read", path, (a..=b).map(|i| format!("{i}\tx\n")).collect::<String>() + "(lines 1-2 of 3)", Value::Null)
    }
    fn file(dir: &Path, name: &str, lines: usize) {
        std::fs::write(dir.join(name), (1..=lines).map(|i| format!("{name} line {i}\n")).collect::<String>()).unwrap();
    }

    #[test]
    fn the_list_is_taken_out_of_the_notes() {
        let (notes, list) = split("## Goal\nA clock\n\n## Keep open\n- a.rs 1-5\n- b.rs\n\n## Next step\nDraw it");
        assert_eq!(notes, "## Goal\nA clock\n\n## Next step\nDraw it");
        assert_eq!(list.trim(), "- a.rs 1-5\n- b.rs");
        assert_eq!(split("## Goal\nA clock"), ("## Goal\nA clock".into(), ""));
    }

    #[test]
    fn lines_move_with_the_changes() {
        // Two lines came in at 10, and five from line 100 on became one.
        let h = hunks("@@ -10,1 +10,3 @@\n+a\n+b\n@@ -100,5 +102,1 @@\n");
        assert_eq!([5, 10, 11, 99, 102, 105, 200].map(|l| moved(l, &h)), [5, 10, 13, 101, 102, 103, 198]);
        let new = hunks("@@ -0,0 +1,40 @@");
        assert_eq!((new[0].at, new[0].now, new[0].new), (1, 1, 40));
    }

    #[test]
    fn keeps_what_was_named_and_what_was_used_last() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        for f in ["a b.rs", "old.rs", "last.rs"] {
            file(p, f, 900);
        }
        file(p, ".env", 3);
        std::fs::write(p.join("x.bin"), [0u8; 90]).unwrap();
        let mut e: Vec<Entry> = [look(1, "old.rs", 1, 50), look(2, "a b.rs", 300, 400), look(3, ".env", 1, 3), look(4, "x.bin", 1, 2), look(5, "last.rs", 700, 720)].concat();
        // Twenty lines came in above, after it looked.
        e.extend(step(6, "edit", "a b.rs", "Changed".into(), json!({"patch": "@@ -10,1 +10,21 @@\n"})));
        let (text, files) = open(&e, p, "- `a b.rs` 310-330 the dial\n- .env\n- nothing.rs 1-9\n- C:/Windows/win.ini", 100_000);
        assert_eq!(files, ["a b.rs", "last.rs", "old.rs"]);
        assert!(text.contains("\n330\ta b.rs line 330\n") && text.contains("\n350\ta b.rs line 350\n") && text.contains("\n720\tlast.rs line 720\n") && text.contains("### old.rs (900 lines in all)"));
        assert!(!text.contains(".env") && !text.contains("win.ini"));
        // Little room: only what was named.
        let (text, files) = open(&e, p, "- a b.rs:310-330", 900);
        assert!(files == ["a b.rs"] && text.len() < 1300, "{files:?} {}", text.len());
        // Nothing named: the newest come first.
        let (_, files) = open(&e, p, "", 2600);
        assert_eq!(files, ["a b.rs", "last.rs"]);
        // Only what happened since the last time counts.
        e.push(Entry::Summary { id: "s".into(), ts: 0, text: String::new(), kept: vec![] });
        assert!(open(&e, p, "", 100_000).1.is_empty());
    }
}
