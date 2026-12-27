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
    /// How one can tell that it's finished, in the agent's words. Empty when there is no clear end.
    pub done_when: String,
}

/// A stage as the model sends it. Without `done_when` the old line stays.
pub struct Sent {
    pub item: PlanItem,
    pub done_when: Option<String>,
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

pub fn sent(v: &Value) -> Vec<Sent> {
    let lines = v.as_array().into_iter().flatten().filter(|s| s["text"].as_str().or(s.as_str()).is_some());
    let line = |s: &Value| s["done_when"].as_str().map(|d| clip(d.trim().trim_start_matches("Done when ").trim_start_matches("done when "), 300));
    items(v).into_iter().zip(lines).map(|(item, s)| Sent { item, done_when: line(s) }).collect()
}

/// The new stages with the times of the old ones. A stage that was only reworded keeps its time through its place.
pub fn merge(old: &[Stage], new: Vec<Sent>) -> Vec<Stage> {
    let kept: Vec<Option<usize>> = new.iter().map(|n| old.iter().position(|o| o.text == n.item.text)).collect();
    let taken = |i: usize| kept.contains(&Some(i));
    new.into_iter()
        .enumerate()
        .map(|(i, n)| {
            // With another finish line, too, it isn't the old stage in new words but another one in its place.
            let same = |i: usize| i < old.len() && !taken(i) && n.done_when.as_ref().is_none_or(|d| *d == old[i].done_when || old[i].done_when.is_empty());
            let from = kept[i].or_else(|| same(i).then_some(i)).map(|i| old[i].clone()).unwrap_or_default();
            Stage { text: n.item.text, status: n.item.status, done_when: n.done_when.unwrap_or_else(|| from.done_when.clone()), ..from }
        })
        .collect()
}

/// Finish lines that came, changed or went, for the chat: the stage, the line before and the line now.
pub fn moved(old: &[Stage], new: &[Stage]) -> Vec<Value> {
    let from = |i: usize, n: &Stage| old.iter().find(|o| o.text == n.text).or_else(|| old.get(i).filter(|o| new.iter().all(|n| n.text != o.text))).map_or("", |o| &o.done_when);
    new.iter().enumerate().filter(|(i, n)| from(*i, n) != n.done_when).map(|(i, n)| serde_json::json!({"stage": n.text, "before": from(i, n), "after": n.done_when})).collect()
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
    let line = if s.done_when.is_empty() { String::new() } else { format!(" You wrote that it's done when {}.", s.done_when.trim_end_matches('.')) };
    let what = format!("the stage \"{}\" has taken {} so far, and {done} of {n} stages are done.{line}", clip(&s.text, 120), time(s.ms));
    Some(if s.late < 2 {
        format!("{what} What does the rest of the road really need from it? If that works, set the stage to done now and move what could still be better to a later stage. If it doesn't work yet, do only what is missing for that.")
    } else {
        format!("{what} You were told this before. Finish it now: bring it into a working state, write down what is missing as a stage at the end of the road map, set this one to done and begin the next. Stay only if nothing after it can work without it, and then say why in your next message.")
    })
}

/// What to say when the only stage left has gone on for hours. Such a stage often has no end, and then nothing can be finished.
pub fn endless(all: &[Stage]) -> Option<String> {
    let mut left = all.iter().filter(|s| s.status != "done");
    let s = left.next().filter(|s| s.ms >= crate::score::patience())?;
    left.next().is_none().then(|| format!("\"{}\" is the only stage left on your road map and has taken {} so far. If it can go on without end, don't keep it open: set it to done, and put the stages from here to what the user wants in its place, each with a finish line they could try or see.", clip(&s.text, 120), time(s.ms)))
}

/// For the model: how many are done, and the others by name.
pub fn lines(all: &[Stage]) -> String {
    let done = all.iter().filter(|s| s.status == "done").count();
    let left: Vec<String> = all.iter().filter(|s| s.status != "done").map(|s| format!("- [{}] {}{}{}", s.status, clip(&s.text, 160), if s.ms > 60_000 { format!(" ({} so far)", time(s.ms)) } else { String::new() }, if s.done_when.is_empty() { String::new() } else { format!(". Done when {}", s.done_when) })).collect();
    format!("{done} of {} stages done{}{}", all.len(), if left.is_empty() { "" } else { ". Left:\n" }, left.join("\n"))
}

/// The road map as it was at the end of these entries.
pub fn at(entries: &[Entry], now: &[Stage]) -> Vec<Stage> {
    let last = entries.iter().rev().find_map(|e| {
        let Entry::Assistant { calls, .. } = e else { return None };
        calls.iter().rev().filter(|c| c.name == "plan").find_map(|c| Some(sent(&crate::util::parse_args(&c.args).ok()?["stages"])).filter(|s| !s.is_empty()))
    });
    last.map(|l| merge(now, l)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(text: &str, status: &str, ms: u64) -> Stage {
        Stage { text: text.into(), status: status.into(), ms, ..Default::default() }
    }
    fn item(text: &str, status: &str) -> Sent {
        Sent { item: PlanItem { text: text.into(), status: status.into() }, done_when: None }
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
    fn finish_lines_stay_until_they_are_changed() {
        let v = serde_json::json!([{"text": "Boot", "status": "doing", "done_when": "Done when the shell answers"}, {"text": "Draw"}]);
        let a = merge(&[], sent(&v));
        assert_eq!((a[0].done_when.as_str(), a[1].done_when.as_str()), ("the shell answers", ""));
        assert_eq!(moved(&[], &a), [serde_json::json!({"stage": "Boot", "before": "", "after": "the shell answers"})]);
        assert!(lines(&a).contains("[doing] Boot. Done when the shell answers\n- [todo] Draw"));
        // Left out, reworded, changed and taken away.
        let b = merge(&a, vec![item("Boot it", "done"), item("Draw", "doing")]);
        assert!(b[0].done_when == "the shell answers" && moved(&a, &b).is_empty());
        let c = merge(&b, sent(&serde_json::json!([{"text": "Boot it", "done_when": ""}, {"text": "Draw", "done_when": "a window opens"}])));
        assert_eq!(moved(&b, &c), [serde_json::json!({"stage": "Boot it", "before": "the shell answers", "after": ""}), serde_json::json!({"stage": "Draw", "before": "", "after": "a window opens"})]);
    }

    #[test]
    fn another_stage_starts_at_nothing() {
        let old = [Stage { done_when: "each function is there".into(), late: 3, ..stage("Functions", "doing", HOUR * 22) }];
        let new = |v| merge(&old, sent(&v));
        let a = new(serde_json::json!([{"text": "Notepad opens", "status": "doing", "done_when": "it shows a text file"}]));
        assert_eq!((a[0].ms, a[0].late), (0, 0));
        // Only reworded, or only a better finish line.
        assert_eq!(new(serde_json::json!([{"text": "More functions", "status": "doing", "done_when": "each function is there"}]))[0].ms, HOUR * 22);
        assert_eq!(new(serde_json::json!([{"text": "Functions", "status": "doing", "done_when": "Notepad draws"}]))[0].ms, HOUR * 22);
    }

    #[test]
    fn a_last_stage_without_end() {
        assert!(endless(&[stage("a", "done", 1), stage("Functions", "doing", HOUR * 4)]).unwrap().starts_with("\"Functions\" is the only stage left on your road map and has taken 4h 0m"));
        assert_eq!(endless(&[stage("a", "doing", HOUR)]), None);
        assert_eq!(endless(&[stage("a", "doing", HOUR * 9), stage("b", "todo", 0)]), None);
        assert_eq!(endless(&[stage("a", "done", HOUR * 9)]), None);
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
