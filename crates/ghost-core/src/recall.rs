//! Looks things up in the part of a chat that was condensed. The notes that took its place leave out most details, but every
//! message is still in the log. This finds them by words, without asking a model.

use crate::history::{border, valid_args, Entry, Session};
use crate::util::clip;
use crate::web::{self, Passage, Wanted};
use chrono::TimeZone;
use serde_json::Value;
use std::collections::HashSet;

/// Entries that are compared closely. The rest hardly shares a word with the question.
const CLOSE: usize = 300;
const PART: usize = 1100;
const ROOM: usize = 9000;
const HITS: usize = 7;

fn time(ts: i64) -> String {
    chrono::Local.timestamp_millis_opt(ts).single().map(|t| t.format("%d %b %H:%M").to_string()).unwrap_or_default()
}

/// What a call was about, in a line.
fn call(name: &str, args: &str) -> String {
    let a: Value = serde_json::from_str(args).unwrap_or_default();
    let of = |k: &str| a[k].as_str().filter(|s| !s.is_empty()).map(|s| clip(&s.split_whitespace().collect::<Vec<_>>().join(" "), 200));
    let what = ["path", "pattern", "query", "url", "title", "action", "id"].iter().find_map(|k| of(k));
    let said = match name {
        "shell" => [of("about"), of("command").map(|c| format!("`{c}`"))].into_iter().flatten().collect::<Vec<_>>().join(": "),
        _ => what.unwrap_or_default(),
    };
    format!("{name} {said}").trim().to_string()
}

/// What an entry says, with a heading: who said it, or which step it is the result of. `e` is the whole one, and `all` may be light.
fn told(all: &[Entry], i: usize, e: &Entry) -> Option<(String, String)> {
    Some(match e {
        Entry::User { text, auto, .. } => (if *auto { "the app" } else { "the user" }.into(), text.clone()),
        Entry::Assistant { reasoning, text, calls, .. } => {
            let mut body = [text.as_str(), reasoning.as_str()].into_iter().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join("\n\n");
            for c in calls.iter().filter(|c| c.name != "recall") {
                // Edits and scripts are often the answer itself.
                let v: Value = serde_json::from_str(&valid_args(c)).unwrap_or_default();
                let long = ["command", "content"].iter().find_map(|k| v[*k].as_str()).map(str::to_string).or_else(|| v["edits"].as_array().map(|e| e.iter().filter_map(|e| e["new"].as_str()).collect::<Vec<_>>().join("\n")));
                body.push_str(&format!("\n\n{}{}", call(&c.name, &c.args), long.map(|l| format!("\n{l}")).unwrap_or_default()));
            }
            ("you".into(), body.trim().to_string())
        }
        Entry::Tool { call_id, name, output, ok, .. } if name != "recall" => {
            let by = all[..i].iter().rev().take(40).find_map(|e| if let Entry::Assistant { calls, .. } = e { calls.iter().find(|c| c.id == *call_id) } else { None });
            (format!("result of {}{}", by.map(|c| call(name, &c.args)).unwrap_or_else(|| name.clone()), if *ok { "" } else { " (failed)" }), output.clone())
        }
        _ => return None,
    })
    .filter(|(_, body)| !body.trim().is_empty())
}

/// Parts of whole lines. Results are rarely prose, so blank lines mean little in them.
fn parts(text: &str) -> Vec<Passage> {
    let mut out: Vec<Passage> = vec![];
    let mut now = String::new();
    let mut put = |now: &mut String| {
        if !now.trim().is_empty() {
            out.push(Passage { under: String::new(), text: now.trim_end().to_string(), at: out.len(), score: 0.0 });
        }
        now.clear();
    };
    for l in text.lines() {
        if !now.is_empty() && now.len() + l.len() > PART {
            put(&mut now);
        }
        now.push_str(&clip(l, PART * 2));
        now.push('\n');
    }
    put(&mut now);
    out
}

pub struct Found {
    /// The place in the chat, which `open` takes.
    pub at: usize,
    pub head: String,
    pub text: String,
}

/// The passages that fit best, from the whole condensed part.
pub fn find(s: &Session, query: &str) -> Vec<Found> {
    let all = &s.entries;
    let old = &all[..border(all)];
    let asked: Vec<String> = web::words(query).into_iter().filter(|w| w.len() > 1).collect::<HashSet<_>>().into_iter().take(64).collect();
    // First roughly: which of the words are in there at all, and how rare they are. One entry after the other, because all of a
    // long chat at once wouldn't fit well into memory.
    let mut has: Vec<(usize, u64)> = vec![];
    s.each(0..old.len(), |i, e| {
        if let Some((h, t)) = told(all, i, &e) {
            let low = format!("{h}\n{t}").to_lowercase();
            has.push((i, asked.iter().enumerate().filter(|(_, w)| low.contains(w.as_str())).fold(0, |m, (n, _)| m | 1 << n)));
        }
    });
    let rare: Vec<f64> = (0..asked.len()).map(|n| (1.0 + has.len() as f64 / (has.iter().filter(|h| h.1 & 1 << n != 0).count() as f64 + 0.5)).ln()).collect();
    let mut rough: Vec<(f64, usize)> = has.iter().filter(|h| h.1 != 0).map(|(i, m)| (rare.iter().enumerate().filter(|(n, _)| m & 1 << n != 0).map(|(_, r)| r).sum::<f64>(), *i)).collect();
    // Of two that fit as well, the newer one is more likely still true.
    rough.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
    rough.truncate(CLOSE);
    let (heads, mut pages): (Vec<(usize, String)>, Vec<(String, Vec<Passage>)>) = rough.iter().filter_map(|(_, i)| told(all, *i, &s.full(*i..*i + 1)[0]).map(|(h, t)| ((*i, h.clone()), (h, parts(&t))))).unzip();
    Wanted::new(query).score(&mut pages);
    let mut hits: Vec<(f64, usize, String, String)> = vec![];
    for ((i, head), (_, list)) in heads.into_iter().zip(pages) {
        let age = 0.85 + 0.15 * i as f64 / old.len().max(1) as f64;
        // What was said is worth more than what scrolled by.
        let kind = match &old[i] { Entry::User { auto: false, .. } => 2.2, Entry::Assistant { .. } => 1.1, Entry::User { .. } => 0.5, _ => 1.0 };
        hits.extend(list.into_iter().filter(|p| p.score > 0.0).map(|p| (p.score * age * kind, i, head.clone(), p.text)));
    }
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    let top = hits.first().map_or(0.0, |h| h.0);
    let (mut left, mut seen, mut per, mut out) = (ROOM, HashSet::new(), std::collections::HashMap::new(), vec![]);
    for (s, at, head, text) in hits {
        let same: String = text.chars().filter(|c| !c.is_whitespace()).take(300).collect();
        if s < top * 0.4 || out.len() == HITS || text.len() > left || *per.entry(at).or_insert(0) == 2 || !seen.insert(same) {
            continue;
        }
        *per.get_mut(&at).unwrap() += 1;
        left -= text.len();
        out.push(Found { at, head, text });
    }
    out
}

pub fn answer(s: &Session, query: &str) -> Result<String, String> {
    let all = &s.entries;
    if border(all) == 0 {
        return Err("Nothing in this chat was condensed yet. Everything that was said is still in front of you.".into());
    }
    let found = find(s, query);
    if found.is_empty() {
        return Ok(format!("Nothing in the condensed part of this chat matches \"{query}\". Try words that stood there, such as a file, a command or a part of a message."));
    }
    let mut out = String::from("From the condensed part of this chat, best first. It shows how things were then, so check files before you rely on it.\n");
    for f in &found {
        out.push_str(&format!("\n## {} · {} · {}\n{}\n", f.at, time(all[f.at].ts()), clip(&f.head, 260), f.text));
    }
    out.push_str("\nTo see one in full with what came right before and after, call recall with open and its number.");
    Ok(out)
}

/// One entry in full, with its neighbours in short.
pub fn open(s: &Session, at: usize) -> Result<String, String> {
    let all = &s.entries;
    if at >= all.len() {
        return Err(format!("This chat has no entry {at}. Use a number that recall gave you."));
    }
    let mut out = String::new();
    let from = at.saturating_sub(3);
    for (i, e) in s.full(from..(at + 4).min(all.len())).iter().enumerate().map(|(n, e)| (from + n, e)) {
        if let Some((head, body)) = told(all, i, e) {
            out.push_str(&format!("## {i} · {} · {}\n{}\n\n", time(all[i].ts()), clip(&head, 400), crate::util::clip_middle(&body, if i == at { 20_000 } else { 1500 })));
        }
    }
    Ok(out.trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::ToolCall;

    fn user(t: &str) -> Entry {
        Entry::User { id: "u".into(), ts: 0, text: t.into(), images: vec![], files: vec![], context: String::new(), auto: false, checkpoint: None }
    }
    fn did(id: &str, cmd: &str, out: &str) -> [Entry; 2] {
        let calls = vec![ToolCall { id: id.into(), name: "shell".into(), args: serde_json::json!({"command": cmd, "about": "Try it"}).to_string() }];
        [
            Entry::Assistant { id: "a".into(), ts: 0, reasoning: String::new(), text: String::new(), calls, usage: Default::default(), stopped: false, think_ms: 0, native: None },
            Entry::Tool { id: "t".into(), ts: 0, call_id: id.into(), name: "shell".into(), ok: true, output: out.into(), images: vec![], view: Value::Null, ms: 0 },
        ]
    }
    fn sum() -> Entry {
        Entry::Summary { id: "s".into(), ts: 0, text: "Notes".into(), kept: vec![] }
    }

    fn chat(all: Vec<Entry>) -> Session {
        Session::new(Default::default(), all)
    }

    #[test]
    fn finds_what_the_notes_left_out() {
        let mut all = vec![user("Make the network driver work")];
        for i in 0..200 {
            all.extend(did(&format!("c{i}"), &format!("cargo build -p part{i}"), &format!("Compiling part{i}\nFinished in {i} s")));
        }
        all.extend(did("x", "dmesg | grep virtio", "virtio_net: feature VIRTIO_NET_F_MRG_RXBUF not negotiated, falling back to small buffers of 1514 bytes"));
        let all = &mut chat(all);
        assert!(answer(all, "virtio").unwrap_err().contains("still in front of you"));
        all.entries.push(sum());
        all.entries.push(user("virtio again"));
        let all = chat(std::mem::take(&mut all.entries));
        let a = answer(&all, "which virtio feature was not negotiated").unwrap();
        assert!(a.contains("MRG_RXBUF") && a.contains("dmesg | grep virtio") && !a.contains("virtio again"), "{a}");
        let at = find(&all, "virtio feature negotiated")[0].at;
        assert!(open(&all, at).unwrap().contains("small buffers"));
        assert!(answer(&all, "zebra crossing").unwrap().starts_with("Nothing in the condensed part"));
        assert!(open(&all, 99_999).is_err());
    }

    #[test]
    fn the_users_words_come_first_and_nothing_twice() {
        let mut all = vec![user("The login page must stay blue, the customer insists on it")];
        for i in 0..30 {
            all.extend(did(&format!("c{i}"), "cat login.css", "login page { color: blue }"));
        }
        all.push(sum());
        let all = chat(all);
        let f = find(&all, "login page blue");
        assert_eq!(f[0].at, 0);
        assert_eq!(f.iter().filter(|f| f.text == "login page { color: blue }").count(), 1);
    }
}
