//! The road map of work that is larger than one task list: its stages, and how long each has taken.

use crate::history::{Entry, PlanItem};
use crate::util::{clip, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Stage {
    pub text: String,
    /// "todo", "doing" or "done"
    pub status: String,
    /// How long the agent has worked on it.
    pub ms: u64,
    /// Since when the clock runs, or 0 while nobody works on it. What came before is in `ms`.
    pub since: i64,
    /// How often the agent was told that it takes long.
    pub late: u32,
}

const HOUR: u64 = 3_600_000;

/// Reads a list from the model's call, whichever words it uses for the states.
pub fn items(v: &Value) -> Vec<PlanItem> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| Some(PlanItem { text: s["text"].as_str().or(s.as_str())?.to_string(), status: match s["status"].as_str() { Some("done" | "completed") => "done", Some("doing" | "in_progress") => "doing", _ => "todo" }.into() }))
        .collect()
}

/// The new stages with the times of the old ones. A stage that was only reworded keeps its time through its place.
pub fn merge(old: &[Stage], new: Vec<PlanItem>) -> Vec<Stage> {
    let kept: Vec<Option<usize>> = new.iter().map(|n| old.iter().position(|o| o.text == n.text)).collect();
    let taken = |i: usize| kept.contains(&Some(i));
    new.into_iter()
        .enumerate()
        .map(|(i, n)| {
            let from = kept[i].or_else(|| (i < old.len() && !taken(i)).then_some(i)).map(|i| old[i].clone()).unwrap_or_default();
            Stage { text: n.text, status: n.status, ..from }
        })
        .collect()
}

/// Books the time that has passed. The clock then runs on for the stage in progress, or stands still.
pub fn tick(all: &mut [Stage], working: bool) {
    let now = now_ms();
    for s in all {
        if s.since > 0 {
            s.ms += (now - s.since).max(0) as u64;
        }
        s.since = if working && s.status == "doing" { now } else { 0 };
    }
}

pub fn open(all: &[Stage]) -> bool {
    all.iter().any(|s| s.status != "done")
}

/// "3h 20m", or "12m".
pub fn time(ms: u64) -> String {
    let m = ms / 60_000;
    if m >= 60 { format!("{}h {}m", m / 60, m % 60) } else { format!("{m}m") }
}

/// How long a stage may take before that is worth a word: three times what the finished ones took, within reason.
fn patience(all: &[Stage]) -> u64 {
    let done: Vec<u64> = all.iter().filter(|s| s.status == "done" && s.ms > 0).map(|s| s.ms).collect();
    if done.len() < 2 { HOUR * 5 / 2 } else { (done.iter().sum::<u64>() / done.len() as u64 * 3).clamp(HOUR, HOUR * 4) }
}

/// What to tell the agent when the stage in progress drags on. Comes again each time that much more has passed.
pub fn drags(all: &mut [Stage]) -> Option<String> {
    let (patience, done, n) = (patience(all), all.iter().filter(|s| s.status == "done").count(), all.len());
    let s = all.iter_mut().find(|s| s.status == "doing")?;
    if n < 2 || s.ms < patience * (s.late as u64 + 1) {
        return None;
    }
    s.late = (s.ms / patience) as u32;
    let what = format!("the stage \"{}\" has taken {} so far, and {done} of {n} stages are done.", clip(&s.text, 120), time(s.ms));
    Some(if s.late < 2 {
        format!("{what} What does the rest of the road really need from it? If that works, set the stage to done now and move what could still be better to a later stage. If it doesn't work yet, do only what is missing for that.")
    } else {
        format!("{what} You were told this before. Finish it now: bring it into a working state, write down what is missing as a stage at the end of the road map, set this one to done and begin the next. Stay only if nothing after it can work without it, and then say why in your next message.")
    })
}

/// For the model: how many are done, and the others by name.
pub fn lines(all: &[Stage]) -> String {
    let done = all.iter().filter(|s| s.status == "done").count();
    let left: Vec<String> = all.iter().filter(|s| s.status != "done").map(|s| format!("- [{}] {}{}", s.status, clip(&s.text, 160), if s.ms > 60_000 { format!(" ({} so far)", time(s.ms)) } else { String::new() })).collect();
    format!("{done} of {} stages done{}{}", all.len(), if left.is_empty() { "" } else { ". Left:\n" }, left.join("\n"))
}

/// The road map as it was at the end of these entries.
pub fn at(entries: &[Entry], now: &[Stage]) -> Vec<Stage> {
    let last = entries.iter().rev().find_map(|e| {
        let Entry::Assistant { calls, .. } = e else { return None };
        calls.iter().rev().filter(|c| c.name == "plan").find_map(|c| Some(items(&crate::util::parse_args(&c.args).ok()?["stages"])).filter(|s| !s.is_empty()))
    });
    last.map(|l| merge(now, l)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(text: &str, status: &str, ms: u64) -> Stage {
        Stage { text: text.into(), status: status.into(), ms, ..Default::default() }
    }
    fn item(text: &str, status: &str) -> PlanItem {
        PlanItem { text: text.into(), status: status.into() }
    }

    #[test]
    fn times_stay_with_their_stage() {
        let old = [stage("Boot", "done", 5), stage("Draw", "doing", 7), stage("Ship", "todo", 0)];
        let new = merge(&old, vec![item("Boot", "done"), item("Sound", "todo"), item("Draw", "done"), item("Ship", "doing")]);
        assert_eq!(new.iter().map(|s| s.ms).collect::<Vec<_>>(), [5, 0, 7, 0]);
        let new = merge(&old, vec![item("Boot", "done"), item("Draw windows", "doing"), item("Ship", "todo")]);
        assert_eq!(new[1], stage("Draw windows", "doing", 7));
    }

    #[test]
    fn the_clock_runs_only_for_work_in_progress() {
        let mut all = [stage("a", "done", 1), stage("b", "doing", 1), stage("c", "todo", 1)];
        all[1].since = now_ms() - 5000;
        tick(&mut all, true);
        assert!(all[0].ms == 1 && all[2].ms == 1 && (5001..6000).contains(&all[1].ms) && all[1].since > 0);
        tick(&mut all, false);
        assert_eq!(all[1].since, 0);
    }

    #[test]
    fn a_stage_that_drags_on_is_mentioned_now_and_then() {
        let mut all = [stage("a", "done", HOUR / 2), stage("b", "done", HOUR / 2), stage("c", "doing", HOUR), stage("d", "todo", 0)];
        assert_eq!(drags(&mut all), None);
        all[2].ms = HOUR * 2;
        assert!(drags(&mut all).unwrap().contains("\"c\" has taken 2h 0m so far, and 2 of 4 stages"));
        assert_eq!(drags(&mut all), None);
        all[2].ms = HOUR * 3 + 1;
        assert!(drags(&mut all).unwrap().contains("told this before"));
        // Without finished ones to compare with, it takes longer.
        let mut first = [stage("a", "doing", HOUR * 2), stage("b", "todo", 0)];
        assert_eq!(drags(&mut first), None);
        first[0].ms = HOUR * 3;
        assert!(drags(&mut first).is_some());
        assert_eq!(drags(&mut [stage("only", "doing", HOUR * 30)]), None);
    }
}
