//! Notices when many commits bring the goal no nearer, for work without a score. Like the score, it only says so once in a while. What follows from it is up to the agent.

use crate::road::time;
use crate::util::{clip, now_ms};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Pace {
    /// Working time since something was last achieved.
    pub worked: u64,
    /// Since when the clock runs, or 0 while nobody works.
    pub since: i64,
    /// Commits in that time, and what the last ones say.
    pub commits: u32,
    pub last: Vec<String>,
    /// How often the agent was asked where this leads, and what it said the last time.
    pub asked: u32,
    pub answer: String,
}

/// Fewer than this say little about a direction.
const FEW: u32 = 10;
const KEPT: usize = 12;

impl Pace {
    pub fn tick(&mut self, working: bool) {
        let now = now_ms();
        if self.since > 0 {
            self.worked += (now - self.since).max(0) as u64;
        }
        self.since = if working { now } else { 0 };
    }

    pub fn add(&mut self, new: &[String]) {
        self.commits += new.len() as u32;
        self.last.extend(new.iter().map(|s| clip(s, 120)));
        self.last.drain(..self.last.len().saturating_sub(KEPT));
    }

    /// Something was achieved, or the user wants something else. Counts from here.
    pub fn begin(&mut self) {
        *self = Self { since: self.since, ..Default::default() };
    }

    /// A stage is finished. When all commits are of one kind, the road was only cut into small pieces, and it still counts as one stretch.
    pub fn stage_done(&mut self) {
        if self.commits < FEW / 2 || !alike(&self.last) {
            self.begin();
        }
    }

    /// What the agent said when it was asked.
    pub fn answered(&mut self, text: &str) {
        self.answer = if text.trim().is_empty() { "nothing about it".into() } else { format!("\"{}\"", clip(&text.split_whitespace().collect::<Vec<_>>().join(" "), 400)) };
    }

    /// Longer each time: after 3 hours of work, then after 9, then after 21. In the middle of a piece of work the question only gets in the way, so it waits for the end of one (`between`), but not forever. `road` is what there is to say about the road map.
    /// Returns what to ask the agent, and the sentence for the user from the second time on.
    pub fn circles(&mut self, between: bool, road: &str, goal: impl FnOnce() -> String) -> Option<(String, Option<String>)> {
        // The app was closed before an answer came.
        let open = self.asked > 0 && self.answer.is_empty();
        let due = crate::score::patience() * ((1 << (self.asked + 1).min(20)) - 1);
        if self.commits < FEW || !(between && open) && self.worked < due + if between { 0 } else { crate::score::patience() / 3 } {
            return None;
        }
        self.asked += !open as u32;
        let before = if self.answer.is_empty() { String::new() } else { format!("\n\nWhen you were asked this before, you said {}. Look at whether it turned out that way.", std::mem::take(&mut self.answer)) };
        let goal = goal();
        let what = if alike(&self.last) { "they are all of one kind" } else { "no stage of a road map was finished with them" };
        let last: Vec<String> = self.last.iter().rev().take(5).rev().map(|s| format!("- {s}")).collect();
        let goal = if goal.is_empty() { String::new() } else { format!("\n\nWhat the user asked for, in their words, oldest first:\n{goal}") };
        Some((
            format!(
                "In {} of work you made {} commits, and {what}. The last ones:\n{}{before}{goal}\n\nBefore you do anything else, decide where this leads, and say it in one or two sentences with your next message. What can the user do now that didn't work before these commits? If you can name it, or if what they want really needs this groundwork first, go on, and say what will be enough of it. If not, this series has become its own goal. Then find the nearest thing they could try themselves, look up what exactly it still lacks, and make that the stage in progress, with a finish line that says what works then. Leave out what it doesn't need, even if it would be easy. A score that counts such things, not steps, shows you whether they come nearer.{road} Either way is fine once you have decided it. If the user asked you to stop, only say where things stand.",
                time(self.worked),
                self.commits,
                last.join("\n")
            ),
            (self.asked > 1 && !open).then(|| format!("{} commits in {} of work, and {what}.", self.commits, time(self.worked))),
        ))
    }
}

/// Whether nearly all of them share a word that means something.
fn alike(all: &[String]) -> bool {
    const PLAIN: [&str; 26] = ["the", "and", "for", "with", "from", "into", "that", "when", "add", "adds", "added", "fix", "fixes", "fixed", "feat", "docs", "test", "tests", "chore", "refactor", "update", "use", "make", "remove", "more", "new"];
    let mut seen = std::collections::HashMap::<String, usize>::new();
    for s in all {
        let words: std::collections::HashSet<String> = s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().filter(|c| c.is_alphabetic()).count() > 2 && !PLAIN.contains(w)).map(String::from).collect();
        for w in words {
            *seen.entry(w).or_default() += 1;
        }
    }
    all.len() > 3 && seen.values().any(|n| n * 5 >= all.len() * 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 3_600_000;

    fn say(all: &[&str]) -> Vec<String> {
        all.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn knows_a_series() {
        assert!(alike(&say(&["M10-63: GDI32 SetPixelV", "M10-64: GDI32 GetNearestColor", "M10-65: GDI32 GetDCOrgEx", "M10-66: GDI32 GetPolyFillMode"])));
        assert!(!alike(&say(&["M6: threads and handles", "M6: events, mutexes and Sleep", "M7: exception dispatch", "M7: C runtime fixture"])));
        assert!(!alike(&say(&["Fix the door", "Fix a window", "Add the roof", "Fix two walls"])) && !alike(&say(&["GDI32 a", "GDI32 b"])));
    }

    #[test]
    fn says_it_seldom() {
        let mut p = Pace::default();
        p.add(&(0..20).map(|i| format!("GDI32 part {i}")).collect::<Vec<_>>());
        assert_eq!((p.commits, p.last.len()), (20, KEPT));
        p.worked = HOUR * 2;
        assert_eq!(p.circles(true, "", String::new), None);
        // In the middle of something it waits a little.
        p.worked = HOUR * 3;
        assert_eq!(p.circles(false, "", String::new), None);
        let mut late = Pace { worked: HOUR * 4, ..p.clone() };
        assert!(late.circles(false, "", String::new).is_some());
        let (text, user) = p.circles(true, "\n\nNo end.", || "- Run any Windows program".into()).unwrap();
        assert!(text.contains("come nearer.\n\nNo end. Either way") && !text.contains("asked this before"));
        assert!(text.starts_with("In 3h 0m of work you made 20 commits, and they are all of one kind.") && text.contains("- GDI32 part 19\n\nWhat the user asked for") && text.contains("- Run any Windows program") && user.is_none(), "{text}");
        // Small stages of the same series don't count as getting anywhere.
        p.stage_done();
        // Nobody answered, so it asks once more and doesn't count that.
        assert!(p.circles(false, "", String::new).is_none() && p.circles(true, "", String::new).unwrap().1.is_none() && p.asked == 1);
        p.answered("Text needs\n  these first.");
        p.worked = HOUR * 8;
        assert_eq!(p.circles(true, "", String::new), None);
        p.worked = HOUR * 9;
        let (text, user) = p.circles(true, "", String::new).unwrap();
        assert!(text.contains("you said \"Text needs these first.\". Look at"), "{text}");
        assert_eq!(user.unwrap(), "20 commits in 9h 0m of work, and they are all of one kind.");
        p.begin();
        assert_eq!((p.commits, p.asked, p.worked), (0, 0, 0));
    }

    #[test]
    fn a_finished_stage_counts() {
        let mut p = Pace { worked: HOUR * 5, ..Default::default() };
        p.add(&say(&["Draw the face", "Ring at noon", "Wind the spring", "Oil the wheels", "Close the case", "Set the hands"]));
        p.stage_done();
        assert_eq!((p.commits, p.worked), (0, 0));
        // A few commits aren't a direction, however long they took.
        p.add(&say(&["One"]));
        p.worked = HOUR * 40;
        assert_eq!(p.circles(true, "", String::new), None);
    }
}
