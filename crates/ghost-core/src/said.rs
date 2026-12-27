//! What the user themselves said in a session, word for word. Notes about it drift when they are rewritten again and again.

use crate::history::Entry;
use crate::util::{clip, clip_middle};
use chrono::TimeZone;

/// The first message usually has the whole order, and the newest what counts now.
const LARGE: usize = 8000;
const OTHER: usize = 1500;
/// For messages that are too old to be kept in full.
const SHORT: usize = 160;
/// This many of the newest aren't shortened.
const WHOLE: usize = 6;

struct Said<'a> {
    ts: i64,
    /// What the agent had asked, when this is an answer.
    to: String,
    text: &'a str,
}

fn all(entries: &[Entry]) -> Vec<Said<'_>> {
    let mut asked = std::collections::HashMap::new();
    let mut out = vec![];
    for e in entries {
        match e {
            Entry::User { ts, text, auto: false, .. } if !text.trim().is_empty() => out.push(Said { ts: *ts, to: String::new(), text: text.trim() }),
            Entry::Assistant { calls, .. } => {
                for c in calls.iter().filter(|c| c.name == "ask") {
                    asked.insert(c.id.as_str(), crate::util::parse_args(&c.args).ok().and_then(|a| Some(a["question"].as_str()?.to_string())).unwrap_or_default());
                }
            }
            Entry::Tool { ts, call_id, name, view, .. } if name == "ask" => {
                if let Some(a) = view["answer"].as_str().filter(|a| !a.trim().is_empty()) {
                    out.push(Said { ts: *ts, to: asked.get(call_id.as_str()).cloned().unwrap_or_default(), text: a.trim() });
                }
            }
            _ => {}
        }
    }
    out
}

/// Shorter messages, like "go on" or "stop when it's safe", hardly ever say what the work is for.
pub const REAL: usize = 60;

/// What the user wants from the work as a whole: the messages that say something, oldest first, in a few lines each. The newest alone is often only a side request.
pub fn wants(entries: &[Entry]) -> String {
    let all = all(entries);
    let mut room = 5000usize;
    let mut out = vec![];
    for (i, s) in all.iter().enumerate().rev() {
        let last = i + 1 == all.len();
        if i > 0 && !last && s.text.chars().count() < REAL {
            continue;
        }
        let text = clip(s.text, if i == 0 { 1500 } else { 600 }).split_whitespace().collect::<Vec<_>>().join(" ");
        // The first one always has its place.
        if i > 0 && !last && text.len() + 1500 > room {
            continue;
        }
        room = room.saturating_sub(text.len());
        out.push(format!("- {text}"));
    }
    out.reverse();
    out.join("\n")
}

/// All of the user's messages, oldest first, within about `room` letters. Older ones are shortened before newer ones.
pub fn section(entries: &[Entry], room: usize) -> String {
    let all = all(entries);
    if all.is_empty() {
        return String::new();
    }
    let last = all.len() - 1;
    let mut most: Vec<usize> = (0..all.len()).map(|i| if i == 0 || i == last { LARGE } else { OTHER }).collect();
    let mut size: usize = all.iter().zip(&most).map(|(s, m)| s.text.len().min(*m) + 40).sum();
    for (i, s) in all.iter().enumerate().take(all.len().saturating_sub(WHOLE)).skip(1) {
        if size <= room {
            break;
        }
        size -= s.text.len().min(most[i]) - s.text.len().min(SHORT);
        most[i] = SHORT;
    }
    // A very long session: the oldest after the first are only counted.
    let mut skip = 0;
    while size > room && skip + 1 < last {
        skip += 1;
        size -= all[skip].text.len().min(most[skip]) + 40;
    }
    let mut out = String::from("## What the user said, word for word\n\nTheir messages in this session, oldest first. Only these are their words. Everything else in these notes is yours, and where the two differ, their words count. Of two messages that differ, the newer one counts.");
    for (i, s) in all.iter().enumerate() {
        if i > 0 && i <= skip {
            if i == 1 {
                out.push_str(&format!("\n\n({skip} older messages left out)"));
            }
            continue;
        }
        let when = chrono::Local.timestamp_millis_opt(s.ts).single().map(|t| t.format("%d %B, %H:%M").to_string()).unwrap_or_default();
        let to = if s.to.is_empty() { String::new() } else { format!(", when you asked \"{}\"", clip(&s.to, 200)) };
        let text = if most[i] == LARGE { clip_middle(s.text, LARGE) } else { clip(s.text, most[i]) };
        out.push_str(&format!("\n\n{when}{}{to}:\n> {}", if i == last { ", the latest" } else { "" }, text.replace('\n', "\n> ")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn said(text: &str, auto: bool) -> Entry {
        Entry::User { id: "m".into(), ts: 1_766_700_000_000, text: text.into(), images: vec![], files: vec![], context: String::new(), auto, checkpoint: None }
    }

    #[test]
    fn only_their_words_and_all_of_them() {
        let entries: Vec<Entry> = [
            said("Build a clock\nwith a bell", false),
            said("<ghost>\nGo on\n</ghost>", true),
            serde_json::from_value(json!({"type": "assistant", "id": "a", "ts": 1, "reasoning": "", "text": "", "calls": [{"id": "c1", "name": "ask", "args": "{\"question\": \"Round or square?\"}"}]})).unwrap(),
            serde_json::from_value(json!({"type": "tool", "id": "t", "ts": 1_766_700_000_000i64, "call_id": "c1", "name": "ask", "ok": true, "output": "The user answered: Round", "view": {"answer": "Round"}})).unwrap(),
            said("why did you stop?", false),
        ]
        .into();
        let s = section(&entries, 30_000);
        assert!(s.contains("> Build a clock\n> with a bell") && s.contains("when you asked \"Round or square?\":\n> Round") && s.contains(", the latest:\n> why did you stop?"), "{s}");
        assert!(!s.contains("Go on"));
        assert_eq!(section(&[said("<ghost>x</ghost>", true)], 100), "");
    }

    #[test]
    fn what_it_is_all_for() {
        let goal = "We should end with an operating system that can run any Windows program, and games too.";
        let entries = [said("Build a loader", false), said("go on", false), said(goal, false), said("<ghost>\nGo on, and on, and on, and on, and on, and on, and on, and on\n</ghost>", true), said("stop when it's safe", false), said("close that window", false)];
        assert_eq!(wants(&entries), format!("- Build a loader\n- {goal}\n- close that window"));
        assert_eq!(wants(&entries[..1]), "- Build a loader");
        let many: Vec<Entry> = (0..200).map(|i| said(&format!("{i} {}", "word ".repeat(400)), false)).collect();
        let s = wants(&many);
        assert!(s.starts_with("- 0 word") && s.contains("\n- 199 word") && s.len() < 6000, "{}", s.len());
    }

    #[test]
    fn a_long_session_keeps_the_ends() {
        let mut entries: Vec<Entry> = (0..100).map(|i| said(&format!("{i:03} {}", "word ".repeat(200)), false)).collect();
        entries[0] = said(&format!("first {}", "x".repeat(6000)), false);
        entries.push(said(&format!("newest {}", "y".repeat(6000)), false));
        let s = section(&entries, 30_000);
        assert!(s.len() < 34_000, "{}", s.len());
        assert!(s.contains(&"x".repeat(6000)) && s.contains(&"y".repeat(6000)) && s.contains("> 099 word"));
        // The newest in between stay whole, older ones become short or are only counted.
        assert!(s.contains(&format!("> 099 {}", "word ".repeat(200).trim_end())) && !s.contains(&format!("> 040 {}", "word ".repeat(200).trim_end())));
        let few = section(&entries, 20_000);
        assert!(few.contains(" older messages left out)") && few.len() < 24_000, "{}", few.len());
    }
}
