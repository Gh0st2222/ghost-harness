//! The agent's working notes: what it learned about the user and the project, one per line in a file the user can edit too.
//! It adds, changes and removes them itself. They are advice it gives itself, never a block.

use crate::instructions::memory_file;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Mutex;

/// More than this isn't read with care any more.
const MOST: usize = 30;
const LONGEST: usize = 8000;
/// Two sessions can write at the same moment.
static WRITING: Mutex<()> = Mutex::new(());

pub const TITLE: &str = "# Your working notes about";

fn read(project: Option<&Path>) -> String {
    std::fs::read_to_string(memory_file(project)).unwrap_or_default()
}

fn write(project: Option<&Path>, lines: &[String]) -> Result<(), String> {
    let file = memory_file(project);
    file.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(anyhow::Error::from).and_then(|_| crate::config::write_atomic(&file, lines.iter().map(|l| format!("{l}\n")).collect::<String>().as_bytes())).map_err(|e| format!("The note can't be saved: {e}"))
}

fn is_note(l: &str) -> bool {
    !l.trim().is_empty() && !l.starts_with('#')
}

/// Without the mark at the start.
fn bare(l: &str) -> &str {
    l.trim().trim_start_matches("- ")
}

/// Both lists as they stand in the instructions. Empty when there are none.
pub fn section(home: &Path) -> String {
    let mut out = String::new();
    for (whom, text) in [("this user, for every project", read(None)), ("this project", read(Some(home)))] {
        if !text.trim().is_empty() {
            out.push_str(&format!("\n{TITLE} {whom}\n\n{}\n", crate::util::clip(text.trim(), 12_000)));
        }
    }
    if out.is_empty() {
        return out;
    }
    format!("{out}\nThese notes are advice from your earlier work, not rules. What the user says now counts more. If the files could have changed, check a note before you rely on it, and change or remove it with `remember` when it no longer holds.\n")
}

/// Whether instructions written earlier still hold the notes as they are now.
pub fn current(system: &str, section: &str) -> bool {
    if section.is_empty() { !system.contains(TITLE) } else { system.contains(section) }
}

/// A number for the state of both lists, 0 for none, to notice that somebody changed them.
pub fn state(home: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let s = section(home);
    if s.is_empty() {
        return 0;
    }
    let mut h = std::hash::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// Does what the agent asks for. Returns what to tell it, and what the interface shows and can undo.
pub fn change(home: &Path, a: &Value) -> Result<(String, Value), String> {
    let _one = WRITING.lock().unwrap();
    let get = |k: &str| a[k].as_str().map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty());
    let need = |k: &str| get(k).ok_or_else(|| format!("`{k}` is missing."));
    let action = get("action").unwrap_or("add".into());
    let why = need("why")?;
    let whose = |about: Option<&Path>| if about.is_none() { "user" } else { "project" };
    let line = |note: String| {
        let from = if a["from"] == "user" { "the user said so" } else { "found while working" };
        let end = |s: &str| if s.ends_with(['.', '!', '?']) { "" } else { "." };
        format!("- {note}{} Why: {why}{} ({from}, {})", end(&note), end(&why), chrono::Local::now().format("%Y-%m-%d"))
    };
    let lists = |about: Option<&Path>| read(about).lines().map(String::from).collect::<Vec<_>>();
    if action == "add" {
        let about = (a["about"] != "user").then_some(home);
        let (note, mut all) = (need("note")?, lists(about));
        let low = note.to_lowercase();
        let first = |l: &str| bare(l).split(" Why: ").next().unwrap_or("").to_lowercase();
        if let Some(l) = [None, Some(home)].into_iter().flat_map(lists).find(|l| is_note(l) && similar::TextDiff::from_words(first(l).as_str(), low.as_str()).ratio() > 0.8) {
            return Err(format!("There is a note like this already: \"{}\". If it needs other words, use change.", bare(&l)));
        }
        let new = line(note);
        let (n, size) = (all.iter().filter(|l| is_note(l)).count(), all.iter().map(|l| l.len() + 1).sum::<usize>());
        if n >= MOST || size + new.len() > LONGEST {
            let why = if n >= MOST { format!("there are {n} notes, and {MOST} is the most") } else { format!("the {n} notes have {size} letters together, this one {}, and {LONGEST} is the most", new.len()) };
            return Err(format!("The list is full: {why}. Shorten or join some with change, or remove those that help least, then add this one. What is done and what comes next needs no note: it belongs in plan.\n{}", all.join("\n")));
        }
        all.push(new.clone());
        write(about, &all)?;
        return Ok((format!("Noted. That makes {} about {}.", if n == 0 { "one note".into() } else { format!("{} notes", n + 1) }, if about.is_none() { "the user" } else { "this project" }), json!({"note": action, "list": whose(about), "after": new, "why": why})));
    }
    if action != "change" && action != "remove" {
        return Err("`action` is add, change or remove.".into());
    }
    let old = need("old")?.to_lowercase();
    let hits: Vec<(Option<&Path>, usize, String)> = [None, Some(home)].into_iter().flat_map(|about| lists(about).into_iter().enumerate().map(move |(i, l)| (about, i, l))).filter(|(_, _, l)| is_note(l) && l.to_lowercase().contains(&old)).collect();
    let (about, i, before) = match &hits[..] {
        [one] => one.clone(),
        [] => return Err(format!("No note contains \"{old}\". These are your notes:\n{}", [None, Some(home)].into_iter().flat_map(lists).collect::<Vec<_>>().join("\n"))),
        _ => return Err(format!("Several notes contain \"{old}\". Copy more words from the one you mean:\n{}", hits.iter().map(|h| h.2.as_str()).collect::<Vec<_>>().join("\n"))),
    };
    let after = if action == "change" { Some(line(need("note")?)) } else { None };
    let mut all = lists(about);
    match &after {
        Some(l) => all[i] = l.clone(),
        None => drop(all.remove(i)),
    }
    write(about, &all)?;
    // A line without a mark was written by hand.
    let theirs = !before.contains("(found while working, ");
    Ok((if after.is_some() { "Changed.".into() } else { "Removed.".into() }, json!({"note": action, "list": whose(about), "before": before, "after": after, "why": why, "theirs": theirs})))
}

/// Takes one change back, as long as its note is still the way it left it.
pub fn undo(home: &Path, view: &Value) -> Result<(), String> {
    let _one = WRITING.lock().unwrap();
    let about = (view["list"] != "user").then_some(home);
    let (before, after) = (view["before"].as_str(), view["after"].as_str());
    let mut all: Vec<String> = read(about).lines().map(String::from).collect();
    match (after, before) {
        (Some(now), _) => {
            let i = all.iter().position(|l| l == now).ok_or("This note was changed again since. You can edit it in Settings, under Memory.")?;
            match before {
                Some(b) => all[i] = b.into(),
                None => drop(all.remove(i)),
            }
        }
        (None, Some(b)) => {
            if all.iter().any(|l| l == b) {
                return Err("This note is back already.".into());
            }
            all.push(b.into());
        }
        _ => return Err("There is nothing to undo.".into()),
    }
    write(about, &all)
}
