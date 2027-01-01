//! Where the time of a session went, worked out from its log. For the user to look at, and one line for the agent when a stage is finished.

use crate::history::{Entry, ToolCall};
use crate::road::time;
use crate::util::{clip, parse_args};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

/// All in milliseconds of real time. Steps that ran side by side count once.
#[derive(Serialize, Default, Debug, PartialEq, Clone)]
pub struct Hours {
    pub think: u64,
    /// Waited for something to appear or to end.
    pub wait: u64,
    /// Commands and helpers it stayed with.
    pub run: u64,
    /// Nobody worked: after an answer, while a question was open, or resting.
    pub idle: u64,
    pub condense: u64,
    /// Files, pages, windows and the rest.
    pub other: u64,
    /// What took longest, by what it was for: the name, its time and how often.
    pub top: Vec<(String, u64, u32)>,
    /// The end of the last thing that is counted here.
    pub until: i64,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Wait,
    Run,
    Idle,
    Other,
}

fn kind(name: &str, a: &Value) -> Kind {
    match name {
        "process" if a["action"] == "stop" || a["action"] == "list" => Kind::Other,
        "process" => Kind::Wait,
        "shell" if a["until"].is_string() || sleeps(a["command"].as_str().unwrap_or("")) => Kind::Wait,
        "shell" | "agent" => Kind::Run,
        "ask" => Kind::Idle,
        _ => Kind::Other,
    }
}

/// Whether a command pauses for a while itself. A second or two is only a part of its work.
fn sleeps(command: &str) -> bool {
    let low = command.to_lowercase();
    low.match_indices("sleep").any(|(i, _)| {
        let rest = low[i + 5..].trim_start().trim_start_matches("-seconds").trim_start_matches("-s ").trim_start();
        rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u64>().is_ok_and(|n| (10..86_400).contains(&n))
    })
}

impl Hours {
    fn add(&mut self, k: Kind, ms: u64) {
        *match k {
            Kind::Wait => &mut self.wait,
            Kind::Run => &mut self.run,
            Kind::Idle => &mut self.idle,
            Kind::Other => &mut self.other,
        } += ms;
    }

    /// Everything but the time in which nobody worked.
    pub fn worked(&self) -> u64 {
        self.think + self.wait + self.run + self.condense + self.other
    }

    /// For the agent, about a stage it has finished. Only facts: what follows from them is up to it.
    pub fn line(&self) -> String {
        let mut parts = vec![(self.wait, "waiting"), (self.think, "thinking"), (self.run, "commands"), (self.other, "files, pages and the rest")];
        parts.retain(|p| p.0 >= 60_000);
        parts.sort_by_key(|p| std::cmp::Reverse(p.0));
        let parts: Vec<String> = parts.into_iter().map(|(ms, what)| format!("{} {what}", time(ms))).collect();
        // Only what stands out.
        let top: Vec<String> = self.top.iter().filter(|t| t.1 * 10 >= self.worked() && t.1 >= 60_000).take(2).map(|(name, ms, n)| format!("\"{}\" {}{}", clip(name, 80), time(*ms), if *n > 1 { format!(" in {n} calls") } else { String::new() })).collect();
        format!("It took {} of work{}{}.", time(self.worked()), if parts.is_empty() { String::new() } else { format!(": {}", parts.join(", ")) }, if top.is_empty() { String::new() } else { format!(". What took longest: {}", top.join(", ")) })
    }
}

/// Adds up everything that happened after `from`.
pub fn of(entries: &[Entry], from: i64) -> Hours {
    let mut h = Hours { until: from, ..Default::default() };
    // One entry earlier, because the time of a thing lies between two of them.
    let first = entries.iter().position(|e| e.ts() > from).unwrap_or(entries.len());
    // Results name a call, and a wait names a job that was started long before.
    let mut calls: HashMap<&str, (&ToolCall, Value)> = HashMap::new();
    let mut jobs: HashMap<&str, String> = HashMap::new();
    let mut top: HashMap<String, (u64, u32)> = HashMap::new();
    let mut before = if first > 0 { entries[first - 1].ts().max(from) } else { entries.first().map_or(from, Entry::ts) };
    let mut ended = first > 0 && matches!(entries[first - 1], Entry::Turn { .. });
    let mut i = 0;
    while i < entries.len() {
        let e = &entries[i];
        if let Entry::Assistant { calls: made, .. } = e {
            for c in made.iter().filter(|c| matches!(c.name.as_str(), "shell" | "process" | "agent" | "ask")) {
                calls.insert(&c.id, (c, parse_args(&c.args).unwrap_or_default()));
            }
        }
        // The results of one step are written down together.
        let mut end = i;
        while let Some(Entry::Tool { call_id, view, .. }) = entries.get(end) {
            if let Some((id, about)) = view["background"].as_str().zip(calls.get(call_id.as_str()).and_then(|c| c.1["about"].as_str())) {
                jobs.insert(id, about.into());
            }
            end += 1;
        }
        if i < first {
            i += 1;
            continue;
        }
        let gap = (e.ts() - before).max(0) as u64;
        before = before.max(e.ts());
        match e {
            Entry::Assistant { .. } => h.think += gap,
            Entry::Summary { .. } => h.condense += gap,
            Entry::User { text, .. } if ended || gap > 60_000 => h.add(if text.contains("\nBackground command \"") { Kind::Wait } else { Kind::Idle }, gap),
            Entry::Tool { .. } => {
                let gap = (entries[end - 1].ts() - e.ts()).max(0) as u64 + gap;
                before = before.max(entries[end - 1].ts());
                let all: Vec<(Kind, u64)> = entries[i..end]
                    .iter()
                    .filter_map(|e| {
                        let Entry::Tool { call_id, name, ms, view, .. } = e else { return None };
                        let none = Value::Null;
                        let a = calls.get(call_id.as_str()).map_or(&none, |c| &c.1);
                        let k = kind(name, a);
                        if matches!(k, Kind::Wait | Kind::Run) && view["background"].is_null() {
                            let what = a["about"].as_str().or(a["title"].as_str()).map(String::from).or_else(|| jobs.get(a["id"].as_str()?).cloned());
                            if let Some(t) = what.filter(|w| !w.is_empty()).map(|w| top.entry(w).or_default()) {
                                *t = (t.0 + (*ms).min(gap), t.1 + 1);
                            }
                        }
                        Some((k, *ms))
                    })
                    .collect();
                let sum: u64 = all.iter().map(|a| a.1).sum();
                for (k, ms) in all {
                    h.add(k, if sum > gap { (ms as u128 * gap as u128 / sum as u128) as u64 } else { ms });
                }
                h.other += gap.saturating_sub(sum);
                i = end;
                ended = false;
                continue;
            }
            _ => h.other += gap,
        }
        ended = matches!(e, Entry::Turn { .. });
        i += 1;
    }
    let mut all: Vec<_> = top.into_iter().map(|(name, (ms, n))| (name, ms, n)).filter(|t| t.1 >= 1000).collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all.truncate(5);
    h.top = all;
    h.until = before;
    h
}

/// When the work on the stage began that has just been finished: right after the one before it, or with the first road map.
pub fn stage_began(entries: &[Entry]) -> Option<i64> {
    let done = |c: &ToolCall| {
        let a = parse_args(&c.args).ok()?;
        let all = crate::road::items(&a["stages"]);
        (!all.is_empty()).then(|| all.iter().filter(|s| s.status == "done").count())
    };
    let mut maps = entries.iter().rev().filter_map(|e| {
        let Entry::Assistant { ts, calls, .. } = e else { return None };
        calls.iter().rev().filter(|c| c.name == "plan" && c.args.contains("stages")).find_map(done).map(|n| (*ts, n))
    });
    let (_, now) = maps.next()?;
    let (mut from, before) = maps.next()?;
    // Sent again without a newly finished stage.
    let least = before.min(now.saturating_sub(1));
    for (ts, n) in maps {
        if n < least {
            break;
        }
        from = ts;
    }
    Some(from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const M: i64 = 60_000;
    fn user(at: i64, text: &str, auto: bool) -> Entry {
        Entry::User { id: "u".into(), ts: at * M, text: text.into(), images: vec![], files: vec![], context: String::new(), auto, checkpoint: None }
    }
    fn says(at: i64, calls: &[(&str, &str, Value)]) -> Entry {
        let calls = calls.iter().map(|(id, name, a)| ToolCall { id: id.to_string(), name: name.to_string(), args: a.to_string() }).collect();
        Entry::Assistant { id: "a".into(), ts: at * M, reasoning: String::new(), text: String::new(), calls, usage: Default::default(), stopped: false, think_ms: 0, native: None }
    }
    fn did(at: i64, id: &str, name: &str, took: i64, view: Value) -> Entry {
        Entry::Tool { id: "t".into(), ts: at * M, call_id: id.into(), name: name.into(), ok: true, output: String::new(), images: vec![], view, ms: (took * M) as u64 }
    }
    fn end(at: i64) -> Entry {
        Entry::Turn { id: "e".into(), ts: at * M, ms: 0, before: None, after: None, files: vec![], cost: 0.0, no_undo: None, pro: None }
    }

    #[test]
    fn every_minute_is_counted_once() {
        let m = |n: u64| n * M as u64;
        let all = [
            user(0, "Build it", false),
            says(5, &[("1", "shell", json!({"command": "cargo test", "about": "Run the tests", "background": true})), ("2", "read", json!({"path": "a"}))]),
            did(6, "2", "read", 0, Value::Null),
            did(6, "1", "shell", 1, json!({"background": "sh_1"})),
            says(8, &[("3", "process", json!({"action": "wait", "id": "sh_1"}))]),
            did(28, "3", "process", 20, Value::Null),
            // Two at the same time: twenty minutes passed, not thirty.
            says(30, &[("4", "shell", json!({"command": "a", "about": "Build"})), ("5", "shell", json!({"command": "Start-Sleep -Seconds 600; b", "about": "Look again"}))]),
            did(50, "4", "shell", 20, Value::Null),
            did(50, "5", "shell", 20, Value::Null),
            says(51, &[]),
            end(51),
            user(60, "<ghost>\nBackground command \"Run\" (sh_1) ended", true),
            says(61, &[]),
            end(61),
            user(100, "Go on", false),
            Entry::Summary { id: "s".into(), ts: 102 * M, text: String::new(), kept: vec![] },
        ];
        let h = of(&all, 0);
        assert_eq!((h.think, h.wait, h.run, h.idle, h.condense, h.other), (m(5 + 2 + 2 + 1 + 1), m(20 + 10 + 9), m(1 + 10), m(39), m(2), 0));
        assert_eq!(h.worked() + h.idle, m(102));
        assert_eq!(h.top, [("Build".into(), m(20), 1), ("Look again".into(), m(20), 1), ("Run the tests".into(), m(20), 1)]);
        assert_eq!((h.until, h.line().as_str()), (102 * M, "It took 1h 3m of work: 39m waiting, 11m thinking, 11m commands. What took longest: \"Build\" 20m, \"Look again\" 20m."));
        // Only the end of it, in the middle of a step, and with a job from before.
        let h = of(&all, 18 * M);
        assert_eq!((h.wait, h.top[2].0.as_str(), h.worked() + h.idle), (m(10 + 10 + 9), "Run the tests", m(84)));
        assert_eq!(of(&all, 200 * M), Hours { until: 200 * M, ..Default::default() });
        assert_eq!(of(&[], 0), Hours::default());
    }

    #[test]
    fn a_pause_in_a_command_is_waiting() {
        assert!(sleeps("Start-Sleep -Seconds 120; cat log") && sleeps("ssh vm 'sleep 60 && tail x'") && sleeps("Start-Sleep 30"));
        assert!(!sleeps("Start-Sleep 2; cat log") && !sleeps("grep sleepy a.txt") && !sleeps("Start-Sleep -Milliseconds 500"));
    }

    #[test]
    fn finds_where_a_stage_began() {
        let map = |at: i64, s: [&str; 3]| says(at, &[("p", "plan", json!({"stages": s.map(|s| json!({"text": s, "status": s}))}))]);
        let all = [map(1, ["doing", "todo", "todo"]), map(5, ["done", "doing", "todo"]), map(7, ["done", "doing", "todo"]), says(8, &[("p", "plan", json!({"steps": []}))]), map(20, ["done", "done", "doing"])];
        assert_eq!((stage_began(&all), stage_began(&all[..2]), stage_began(&all[..1])), (Some(5 * M), Some(M), None));
    }
}
