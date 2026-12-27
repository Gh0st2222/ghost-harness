//! A number that shows whether the goal comes nearer. The agent picks it and may change or drop it at any time.
//! The app only measures it now and then, shows the user the line, and says once in a while when it stands still. It never stops or refuses anything.

use crate::road::time;
use crate::util::{clip, now_ms};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Point {
    pub ts: i64,
    /// How long the agent had worked with this score by then.
    pub at: u64,
    pub value: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Score {
    pub name: String,
    pub command: String,
    pub target: Option<f64>,
    /// When it was chosen.
    pub set: i64,
    pub points: Vec<Point>,
    /// Working time since then.
    pub worked: u64,
    /// Since when the clock runs, or 0 while nobody works.
    pub since: i64,
    /// `worked` when the number last moved, and the commits after that.
    pub moved: u64,
    pub commits: u32,
    /// How often the agent was told that it stands still.
    pub asked: u32,
    /// Why the last measurement gave no number.
    pub trouble: String,
    /// `worked` at the last measurement.
    pub looked: u64,
    /// The user allowed this command, so it may run again in modes that ask.
    pub allowed: bool,
}

const MOST: usize = 120;
/// At least this much work between two measurements.
const GAP: Duration = Duration::from_secs(300);
/// And at most about this much.
const LONG: Duration = Duration::from_secs(2700);

/// How long the number may stand still before the agent is told. The tests can't wait for hours.
pub fn patience() -> u64 {
    std::env::var("GHOST_PATIENCE").ok().and_then(|s| s.parse().ok()).unwrap_or(3 * 3600) * 1000
}

pub fn show(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 { format!("{v:.0}") } else { let s = format!("{v:.3}"); s.trim_end_matches('0').to_string() }
}

/// The first number in the last line that has one: 213 in "213 of 1,969 functions".
pub fn number(text: &str) -> Option<f64> {
    use regex::Regex;
    use std::sync::LazyLock;
    static N: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[^\w.])(-?(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?)").unwrap());
    let plain = crate::shell::strip_ansi(text);
    plain.lines().rev().find_map(|l| N.captures(l)?[1].replace(',', "").parse().ok())
}

impl Score {
    /// Books the time that has passed. The clock then runs on, or stands still.
    pub fn tick(&mut self, working: bool) {
        let now = now_ms();
        if self.since > 0 {
            self.worked += (now - self.since).max(0) as u64;
        }
        self.since = if working { now } else { 0 };
    }

    pub fn last(&self) -> Option<f64> {
        self.points.last().map(|p| p.value)
    }

    fn reached(&self) -> bool {
        // From which side it comes doesn't matter: only being there counts.
        self.target.is_some() && self.last() == self.target
    }

    fn flat(&self) -> u64 {
        self.worked.saturating_sub(self.moved)
    }

    /// Longer each time: after 3 hours of work, then after 9, then after 21.
    fn stands_still(&self) -> bool {
        !self.points.is_empty() && !self.reached() && self.flat() >= patience() * ((1 << (self.asked + 1).min(20)) - 1)
    }

    /// Whether it's time to measure again.
    pub fn due(&self, committed: bool) -> bool {
        let gap = self.worked.saturating_sub(self.looked);
        let least = GAP.as_millis() as u64;
        gap >= LONG.as_millis() as u64 || committed && gap >= least.min(patience() / 4) || self.stands_still() && gap >= least.min(patience() / 4)
    }

    /// Notes a measurement. Returns what to tell the agent, and whether the user should hear of it too.
    pub fn add(&mut self, value: f64) -> Option<(String, bool)> {
        self.looked = self.worked;
        self.trouble.clear();
        let p = Point { ts: now_ms(), at: self.worked, value };
        let before = self.last();
        let n = self.points.len();
        if n > 1 && self.points[n - 1].value == value && self.points[n - 2].value == value {
            // The end of a level stretch just moves along.
            self.points[n - 1] = p;
        } else {
            self.points.push(p);
        }
        if self.points.len() > MOST {
            let mut i = 0;
            // The older half gets coarser. The start stays.
            self.points.retain(|_| { i += 1; i > MOST / 2 || i % 2 == 1 });
        }
        if before != Some(value) {
            (self.moved, self.commits, self.asked) = (self.worked, 0, 0);
            return before.map(|b| (format!("your score \"{}\" went from {} to {}{}.", clip(&self.name, 80), show(b), show(value), self.of()), false));
        }
        if !self.stands_still() {
            return None;
        }
        self.asked += 1;
        let commits = match self.commits { 0 => String::new(), 1 => " and 1 commit".into(), n => format!(" and {n} commits") };
        Some((
            format!("your score \"{}\" is still {}{} after {} of work{commits}. Is what you're doing now the shortest way to move it? If it is, for example because this groundwork has to come first, just go on. If the number doesn't show what matters, choose a better one or drop it, with plan. This is only a fact to think about, not an order.", clip(&self.name, 80), show(value), self.of(), time(self.flat())),
            self.asked > 1,
        ))
    }

    fn of(&self) -> String {
        self.target.map_or(String::new(), |t| format!(" (target {})", show(t)))
    }

    /// For the model.
    pub fn line(&self) -> String {
        let now = match self.last() {
            Some(v) => format!("{}{}", show(v), self.of()),
            None => "not measured yet".into(),
        };
        let still = if self.flat() > 3_600_000 { format!(", unchanged for {} of work", time(self.flat())) } else { String::new() };
        let trouble = if self.trouble.is_empty() { String::new() } else { format!(". The last measurement failed: {}", self.trouble) };
        format!("{}: {now}{still}{trouble}", clip(&self.name, 80))
    }

    /// For the notification.
    pub fn standing(&self) -> String {
        format!("{} is still {} after {} of work.", clip(&self.name, 80), show(self.last().unwrap_or_default()), time(self.flat()))
    }
}

/// A paragraph for the model, or nothing.
pub fn section(s: &Option<Score>) -> String {
    s.as_ref().map(|s| format!("\nYour score, which the app measures now and then: {}\n", s.line())).unwrap_or_default()
}

/// The score as it was when this much of the conversation existed.
pub fn at(s: Option<Score>, ts: i64) -> Option<Score> {
    let mut s = s.filter(|s| s.set <= ts)?;
    s.points.retain(|p| p.ts <= ts);
    s.tick(false);
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 3_600_000;

    #[test]
    fn finds_the_number() {
        for (text, n) in [("213\n", 213.0), ("building...\n12/20 programs run\n", 12.0), ("total 1,969 lines", 1969.0), ("v2 score: 0.75", 0.75), ("\x1b[32m-3\x1b[0m\n\n", -3.0), ("a1b2\n7%", 7.0)] {
            assert_eq!(number(text), Some(n), "{text}");
        }
        assert_eq!(number("error: no such file"), None);
        assert_eq!((show(3.0), show(0.75), show(1e6)), ("3".into(), "0.75".into(), "1000000".into()));
    }

    #[test]
    fn says_little_and_less_often() {
        let mut s = Score { name: "Programs that run".into(), ..Default::default() };
        assert_eq!(s.add(0.0), None);
        s.worked = HOUR * 2;
        assert_eq!(s.add(0.0), None);
        (s.worked, s.commits) = (HOUR * 3, 20);
        let (text, user) = s.add(0.0).unwrap();
        assert!(text.contains("\"Programs that run\" is still 0 after 3h 0m of work and 20 commits") && !user, "{text}");
        s.worked = HOUR * 8;
        assert_eq!(s.add(0.0), None);
        s.worked = HOUR * 9;
        assert!(s.add(0.0).unwrap().1);
        s.worked = HOUR * 20;
        assert_eq!(s.add(0.0), None);
        // It moved, so the patience is new.
        assert_eq!(s.add(1.0).unwrap(), ("your score \"Programs that run\" went from 0 to 1.".into(), false));
        assert_eq!((s.asked, s.commits, s.points.len()), (0, 0, 3));
        // And at the target nobody has to be asked.
        (s.target, s.worked) = (Some(1.0), HOUR * 60);
        assert_eq!(s.add(1.0), None);
    }

    #[test]
    fn stays_small() {
        let mut s = Score::default();
        for i in 0..1000 {
            s.worked += 1000;
            s.add(i as f64);
        }
        assert!(s.points.len() <= MOST && s.points[0].value == 0.0 && s.last() == Some(999.0));
        assert!(s.points.windows(2).all(|w| w[0].at < w[1].at));
    }

    #[test]
    fn when_to_measure() {
        let mut s = Score { worked: 60_000, ..Default::default() };
        assert!(!s.due(true));
        s.worked = 400_000;
        assert!(s.due(true) && !s.due(false));
        s.worked = HOUR;
        assert!(s.due(false));
    }

    #[test]
    fn going_back() {
        let s = Score { set: 5, points: vec![Point { ts: 6, ..Default::default() }, Point { ts: 9, ..Default::default() }], ..Default::default() };
        assert_eq!(at(Some(s.clone()), 7).unwrap().points.len(), 1);
        assert_eq!(at(Some(s), 4), None);
    }
}
