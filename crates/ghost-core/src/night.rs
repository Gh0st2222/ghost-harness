//! What happened while the user slept, in the few lines they want to read over coffee.

use crate::history::{Away, Entry, Meta};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Slept {
    pub from: i64,
    pub to: i64,
    pub cost: f64,
    /// Tasks and stages that were finished meanwhile, in their order.
    pub done: Vec<String>,
    /// What the task list still has.
    pub open: Vec<String>,
    pub files: usize,
    pub added: u64,
    pub removed: u64,
    pub commits: u32,
    /// What only the user can do, in the agent's words.
    pub need: String,
    /// Why Ghost stopped before the agent did.
    pub why: String,
}

/// Shorter than this nobody slept.
const SHORT: i64 = 10 * 60_000;

/// None when there is nothing worth a report.
pub fn report(entries: &[Entry], meta: &Meta, away: &Away, need: &str, why: &str, now: i64) -> Option<Slept> {
    let short = if std::env::var_os("GHOST_GRACE").is_some() { 0 } else { SHORT };
    if now - away.since < short {
        return None;
    }
    let (mut before, mut done, mut seen) = (HashSet::new(), vec![], HashSet::new());
    let mut files: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for e in entries {
        match e {
            Entry::Assistant { ts, calls, .. } => {
                for c in calls.iter().filter(|c| c.name == "plan") {
                    let a: Value = serde_json::from_str(&c.args).unwrap_or_default();
                    for p in [&a["steps"], &a["stages"]].into_iter().flat_map(crate::road::items).filter(|p| p.status == "done") {
                        let text = p.text;
                        if *ts < away.since {
                            before.insert(text);
                        } else if !before.contains(&text) && seen.insert(text.clone()) {
                            done.push(text);
                        }
                    }
                }
            }
            Entry::Turn { ts, files: f, .. } if *ts >= away.since => {
                for f in f {
                    let n = files.entry(f.path.clone()).or_default();
                    *n = (n.0 + f.added as u64, n.1 + f.removed as u64);
                }
            }
            _ => {}
        }
    }
    Some(Slept {
        from: away.since,
        to: now,
        cost: (meta.total.cost - away.start).max(0.0),
        done,
        open: meta.plan.iter().filter(|p| p.status != "done").map(|p| p.text.clone()).collect(),
        files: files.len(),
        added: files.values().map(|n| n.0).sum(),
        removed: files.values().map(|n| n.1).sum(),
        commits: 0,
        need: need.trim().into(),
        why: why.trim().into(),
    })
}

/// How many commits the project got since then.
pub async fn commits(project: &str, since: i64) -> u32 {
    crate::git::count_since(std::path::Path::new(project), since / 1000).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{FileStat, PlanItem, ToolCall, Usage};

    fn plan(ts: i64, steps: &str) -> Entry {
        Entry::Assistant { id: "a".into(), ts, reasoning: String::new(), text: String::new(), calls: vec![ToolCall { id: "c".into(), name: "plan".into(), args: format!("{{\"steps\":[{steps}]}}") }], usage: Usage::default(), stopped: false, think_ms: 0, native: None }
    }
    fn turn(ts: i64, path: &str, added: u32) -> Entry {
        Entry::Turn { id: "t".into(), ts, ms: 1, before: None, after: None, files: vec![FileStat { path: path.into(), added, removed: 1, kind: "modified".into() }], cost: 0.1, no_undo: None, pro: None }
    }

    #[test]
    fn tells_only_what_happened_meanwhile() {
        let done = |t: &str| format!("{{\"text\":\"{t}\",\"status\":\"done\"}}");
        let all = [plan(5, &done("Old")), turn(6, "x", 9), plan(20, &format!("{},{}", done("Old"), done("New"))), turn(21, "a", 3), plan(30, &format!("{},{}", done("New"), done("Newer"))), turn(31, "a", 2), turn(32, "b", 1)];
        let meta = Meta { total: Usage { cost: 3.0, ..Default::default() }, plan: vec![PlanItem { text: "Last".into(), status: "todo".into() }], ..Default::default() };
        let away = Away { since: 10, start: 1.0, ..Default::default() };
        let r = report(&all, &meta, &away, "a key", "", 10 + SHORT).unwrap();
        assert_eq!((r.done, r.open, r.files, r.added, r.removed, r.cost), (vec!["New".to_string(), "Newer".into()], vec!["Last".to_string()], 2, 6, 3, 2.0));
        assert!(report(&all, &meta, &away, "", "", 20).is_none());
    }
}
