//! A team: one orchestrator, several agents and a board of tasks that leads to a goal.
//!
//! Every member is a normal session, so its chat, tools, condensing and limits are the ones Ghost has anyway. What makes them a
//! team is here: the board, who works on what, the messages between them, and the way a task's work gets into the version they
//! share. In a Git project each member has its own copy. An agent's finished work is kept under a name of its own, so the agent is
//! free for the next task while the orchestrator checks it, and nothing is lost when an agent leaves in the middle of something.
//!
//! A long goal goes in stages (`Stage`). When one is finished, its work goes into the user's project, its tasks leave the board and
//! the next one begins, without anybody having to ask for it. What only the user can do is collected in a list (`Want`).
//!
//! Nobody polls. A change on the board, the end of a turn or a message calls `team_step`, which hands out what is ready and wakes
//! the orchestrator when it has something to decide.

use crate::config::{write_atomic, Mode};
use crate::engine::{Engine, Event, Kind, Live};
use crate::git;
use crate::history::{self, Entry, Meta, Session};
use crate::tools::{tool, Ctx, Output};
use crate::util::{clip, home, id, now_ms, show};
use anyhow::{bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// More than this only get in each other's way.
pub const MOST: usize = 12;
/// Messages that are kept, and how many of them the window gets with every change.
const POSTS: usize = 400;
const SHOWN: usize = 60;
/// From here on an agent begins its next task with a short summary instead of everything it did before.
const LONG: u64 = 24_000;
/// How long the user's check may take. Testing a whole system can take hours.
const CHECK: Duration = Duration::from_secs(4 * 3600);
/// How often the orchestrator is woken without anything moving, before the user is asked to look.
const QUIET: u32 = 3;
/// The most stages a goal can have.
const STAGES: usize = 80;
/// How many finished tasks of a stage the models see one by one.
const FRESH: usize = 8;
/// How long to wait after an error, by how many came in a row.
const REST: [u64; 6] = [20, 60, 180, 600, 1200, 1800];
const NAMES: [&str; 24] = ["Mia", "Leo", "Ada", "Max", "Zoe", "Sam", "Ivy", "Ben", "Eva", "Kai", "Uma", "Tom", "Lia", "Jon", "Amy", "Rio", "Fay", "Gus", "Noa", "Eli", "Kim", "Ned", "Ola", "Pia"];

/// The place of a session in a team, kept with the session.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Seat {
    pub team: String,
    pub lead: bool,
    /// The folder the user chose. Notes and permissions belong to it.
    pub home: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Working,
    /// By the user, or because something needs them. `note` says why.
    Paused,
    /// The result can't go into the project before the user decides something.
    Asking,
    Done,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// Not begun. Ready once everything it needs is done.
    #[default]
    Open,
    Working,
    /// Waits for the orchestrator's check.
    Review,
    Done,
    /// The agent can't go on with it.
    Stuck,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Task {
    pub id: u32,
    pub title: String,
    /// Everything the agent has to know.
    pub detail: String,
    /// Tasks that must be done before.
    pub needs: Vec<u32>,
    /// Who should do it. None for whoever is free.
    pub wanted: Option<String>,
    /// Who has it, or had it last.
    pub owner: Option<String>,
    pub state: Step,
    /// Goes before the others.
    pub first: bool,
    /// The request to the user it waits for, or 0.
    pub user: u32,
    /// What the next one to work on it has to know: why it came back, or what its last owner left.
    pub note: String,
    /// The state its work begins from, when somebody worked on it before.
    pub from: Option<String>,
    /// The agent's own words when it was finished.
    pub report: String,
    pub stat: git::Stat,
    pub commit: Option<String>,
    /// How often it was handed out.
    pub tries: u32,
    pub begun: i64,
    pub ended: i64,
    /// Time of work in milliseconds, and since when it runs.
    pub ms: u64,
    pub since: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Member {
    /// Its session.
    pub id: String,
    pub name: String,
    pub lead: bool,
    /// Which colour the window gives it.
    pub hue: u32,
    /// What it is best used for, and how it should work, in the user's words.
    pub about: String,
    pub task: Option<u32>,
    /// What it finished, newest last.
    pub did: Vec<u32>,
    pub joined: i64,
    /// The user wants it to go. It first comes to a safe point.
    pub leaving: bool,
    pub gone: bool,
    /// The user stopped it, so it waits for them.
    pub held: bool,
    pub cost: f64,
    /// Read, read from the cache, and written.
    pub tokens: [u64; 3],
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Post {
    pub n: u64,
    pub ts: i64,
    /// Members by id. Empty for the app, "user" for the person, and "all" for everybody.
    pub from: String,
    pub to: String,
    /// "give", "done", "back", "take", "stuck", "say", "ask", "need", "join", "leave", "goal", "stage" or "end"
    pub kind: String,
    pub text: String,
    pub task: u32,
}

/// What came into the user's project.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Landed {
    pub commits: u32,
    pub into: String,
    /// Where the user's branch stood before, to go back to.
    pub before: String,
    pub stat: git::Stat,
}

/// A part of a long way to the goal that ends with something the user could try. The first one that isn't done is the one they work on.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Stage {
    pub text: String,
    /// How one can tell that it's finished.
    pub done_when: String,
    /// The orchestrator wants the user to see it before the next one begins.
    pub look: bool,
    pub done: bool,
    /// What came of it: the numbers of its tasks, the orchestrator's report, and what it brought into the project.
    pub tasks: Vec<u32>,
    pub report: String,
    pub landed: Option<Landed>,
    /// How long somebody worked in it, in milliseconds, and what it cost.
    pub ms: u64,
    pub cost: f64,
    pub ended: i64,
}

/// Something only the user can do, such as signing in somewhere. The others go on meanwhile.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Want {
    pub n: u32,
    pub text: String,
    /// Who asked for it. Empty for the app.
    pub from: String,
    /// "open", "done", "no" when the user won't do it, or "gone" when nobody needs it any more.
    pub state: String,
    pub answer: String,
    pub ts: i64,
    pub ended: i64,
}

/// Something the orchestrator changed about the team itself. The user sees each one and can undo it.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Change {
    pub n: u32,
    pub ts: i64,
    /// "goal", "check", "add", "remove", "about", "model" or "effort"
    pub what: String,
    /// The agent it is about, by id and by the name it had.
    pub who: String,
    pub name: String,
    pub before: String,
    pub after: String,
    pub why: String,
    pub undone: bool,
    /// An agent that had to go, so that it can come back.
    pub was: Option<New>,
}

impl Change {
    /// For the user, in one sentence.
    fn said(&self) -> String {
        let (name, after) = (&self.name, clip(&self.after, 300));
        match self.what.as_str() {
            "goal" => "Wrote the goal more precisely.".into(),
            "check" if self.before.is_empty() => format!("Set the team’s check: {after}"),
            "check" => format!("Changed the team’s check to: {after}"),
            "add" => format!("Added {name} to the team{}", if after.is_empty() { ".".into() } else { format!(": {after}") }),
            "remove" => format!("Took {name} out of the team."),
            "about" => format!("Gave {name} another role: {after}"),
            "model" => format!("Gave {name} the model {after}."),
            _ => format!("Set the effort of {name} to {after}."),
        }
    }
}

/// Something only the user can decide.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Question {
    pub title: String,
    pub text: String,
    /// What each button does and says.
    pub options: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Team {
    pub id: String,
    pub name: String,
    pub goal: String,
    /// The folder the user chose.
    pub project: String,
    /// Each member has its own copy. Otherwise they share the folder.
    pub git: bool,
    pub state: State,
    pub note: String,
    pub ask: Option<Question>,
    pub mode: Mode,
    /// What it may cost in dollars, 0 for no limit.
    pub limit: f64,
    /// A command of the user that has to pass before a task counts as finished. Empty for none.
    pub check: String,
    pub created: i64,
    pub updated: i64,
    /// Time in which somebody worked, in milliseconds.
    pub ms: u64,
    pub members: Vec<Member>,
    pub tasks: Vec<Task>,
    /// The final check, which everything leads to.
    pub last: Task,
    /// What every agent has to know: interfaces, names, conventions.
    pub rules: String,
    pub posts: Vec<Post>,
    pub landed: Option<Landed>,
    /// Without Git: which task a file belongs to until it's accepted.
    pub claims: BTreeMap<String, u32>,
    /// The next number for a task.
    pub next: u32,
    /// The way to the goal, when it's a long one.
    pub stages: Vec<Stage>,
    /// The user wants to look at each stage before the next one begins.
    pub look: bool,
    /// The time and cost at which the stage in progress began.
    pub leg_ms: u64,
    pub leg_cost: f64,
    /// The tasks of finished stages. They have a file of their own, because the rest is saved with every change.
    #[serde(skip)]
    pub past: Vec<Task>,
    pub wants: Vec<Want>,
    /// The user's own words, once the orchestrator has written the goal more precisely.
    pub first_goal: String,
    /// How many agents the orchestrator may have, at least and at most. 0 while the user hasn't said anything: then it keeps those it has.
    pub few: u32,
    pub many: u32,
    /// What the orchestrator changed about the team, and up to which one the user has seen them.
    pub changes: Vec<Change>,
    pub seen: u32,
}

/// What a member does at this moment. Only in memory.
#[derive(Clone, Debug, Default)]
struct Now {
    /// "think", "write", "run", "ask" or "rest". Empty when it does nothing.
    what: &'static str,
    text: String,
    since: i64,
    /// Changes with every start, so an old timer knows that it's too late.
    turn: u64,
    /// A timer will wake it.
    timer: bool,
    /// It asked somebody and waits for the answer.
    waits: bool,
    /// Turns in a row that brought nothing, and that ended with an error.
    idle: u32,
    fails: u32,
}

pub(crate) struct Desk {
    pub id: String,
    team: Mutex<Team>,
    now: Mutex<HashMap<String, Now>>,
    /// One at a time hands out tasks and changes the shared version.
    turn: tokio::sync::Mutex<()>,
    /// One check at a time, because it may need something there is only one of, like a test machine.
    checks: tokio::sync::Mutex<()>,
    /// The window will be told soon.
    told: AtomicBool,
    quiet: Mutex<u32>,
    /// Since when somebody works.
    since: Mutex<Option<i64>>,
}

fn folder() -> PathBuf {
    home().join("teams")
}
/// Where the tasks of a team's finished stages are. Written once for each stage.
fn past_file(team: &str) -> PathBuf {
    folder().join(format!("{team}.past"))
}
fn keep_past(t: &Team) {
    if let Ok(b) = serde_json::to_vec(&t.past) {
        let _ = std::fs::create_dir_all(folder());
        let _ = write_atomic(&past_file(&t.id), &b);
    }
}

/// The first letters of a goal, as a name.
fn short(goal: &str) -> String {
    let line = goal.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("New team");
    let first = line.split_terminator(['.', ':', ';', '!', '?']).next().unwrap_or(line);
    let mut out = String::new();
    for w in first.split_whitespace() {
        if !out.is_empty() && out.chars().count() + w.chars().count() > 44 {
            out.push('…');
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    clip(&out, 60)
}

fn minutes(ms: u64) -> String {
    match ms / 60_000 {
        0 => format!("{} s", ms / 1000),
        m if m < 60 => format!("{m} min"),
        m => format!("{} h {} min", m / 60, m % 60),
    }
}

fn of_stat(s: &git::Stat) -> String {
    if s.files == 0 { "No files changed".into() } else { format!("{} file{}, +{} −{}", s.files, if s.files == 1 { "" } else { "s" }, s.added, s.removed) }
}

impl Team {
    fn member(&self, id: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.id == id)
    }
    fn member_mut(&mut self, id: &str) -> Option<&mut Member> {
        self.members.iter_mut().find(|m| m.id == id)
    }
    pub fn lead(&self) -> &Member {
        &self.members[0]
    }
    /// The agents that are still here.
    fn agents(&self) -> impl Iterator<Item = &Member> {
        self.members.iter().filter(|m| !m.lead && !m.gone)
    }
    /// How many agents the orchestrator may have.
    fn range(&self) -> (usize, usize) {
        let here = self.agents().filter(|m| !m.leaving).count().max(1);
        let many = if self.many == 0 { here } else { self.many as usize };
        ((self.few.max(1) as usize).min(many), many)
    }
    /// Whether the orchestrator may go from the agents it has to so many. Outside of the range, which only the user's own changes lead to, it may come closer to it.
    fn may_have(&self, count: usize) -> Result<(), String> {
        let (few, many) = self.range();
        let here = self.agents().filter(|m| !m.leaving).count();
        if count > many && count > here {
            return Err(format!("The user allows {many} agent{} at most, and that would make {count}. Only they can change that. If more would really help, tell them why in your next report, and go on with those you have.", if many == 1 { "" } else { "s" }));
        }
        if count < few && count < here {
            return Err(format!("The user wants at least {few} agent{} in the team, and that would leave {count}.", if few == 1 { "" } else { "s" }));
        }
        Ok(())
    }
    /// The goal as it stands now, and the user's own words if the orchestrator has changed them.
    fn whole_goal(&self) -> String {
        if self.first_goal.is_empty() { self.goal.clone() } else { format!("{}\n\nThat's how you wrote it more precisely. These are the user's own words, and they count where the two differ:\n\n{}", self.goal, self.first_goal) }
    }
    /// Writes down what the orchestrator changed, for the user.
    fn changed(&mut self, c: Change) {
        let lead = self.lead().id.clone();
        self.post(&lead, "user", "set", 0, &format!("{}{}", c.said(), if c.why.is_empty() { String::new() } else { format!("\n{}", c.why) }));
        let n = self.changes.last().map_or(1, |x| x.n + 1);
        self.changes.push(Change { n, ts: now_ms(), ..c });
        if self.changes.len() > 200 {
            self.changes.remove(0);
        }
    }

    /// A task on the board, or one of a finished stage.
    pub fn task(&self, id: u32) -> Option<&Task> {
        self.tasks.iter().chain(&self.past).find(|t| t.id == id)
    }
    fn task_mut(&mut self, id: u32) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }
    fn name_of(&self, id: &str) -> String {
        match id {
            "" => "Ghost".into(),
            "user" => "the user".into(),
            "all" => "everybody".into(),
            _ => self.member(id).map_or("somebody".into(), |m| m.name.clone()),
        }
    }
    pub fn cost(&self) -> f64 {
        self.members.iter().map(|m| m.cost).sum()
    }
    pub fn done(&self) -> usize {
        self.tasks.iter().filter(|t| t.state == Step::Done).count()
    }
    /// Everything before the final check is done.
    fn all_done(&self) -> bool {
        !self.tasks.is_empty() && self.tasks.iter().all(|t| t.state == Step::Done)
    }
    /// What it needs that isn't done yet. A task that was taken out holds nobody up.
    pub fn open_needs(&self, t: &Task) -> Vec<u32> {
        t.needs.iter().filter(|n| self.task(**n).is_some_and(|t| t.state != Step::Done)).copied().collect()
    }
    fn ready(&self, t: &Task) -> bool {
        t.state == Step::Open && t.user == 0 && self.open_needs(t).is_empty()
    }
    /// The stage they work on, counted from 0.
    pub fn stage(&self) -> Option<usize> {
        self.stages.iter().position(|s| !s.done)
    }
    /// Whether another stage follows this one.
    fn goes_on(&self) -> bool {
        self.stages.iter().filter(|s| !s.done).count() > 1
    }
    fn open_wants(&self) -> impl Iterator<Item = &Want> {
        self.wants.iter().filter(|w| w.state == "open")
    }
    /// Whether the user has to do something before anything on the board can go on.
    fn waits_for_user(&self) -> bool {
        self.tasks.iter().any(|t| t.user > 0) && self.tasks.iter().all(|t| matches!(t.state, Step::Open | Step::Done) && !self.ready(t))
    }

    /// The stages from now on, as the orchestrator sends them. Those that are done stay as they are. None when it sent nothing new.
    fn new_road(&self, v: &Value) -> anyhow::Result<Option<Vec<Stage>>> {
        let mut out: Vec<Stage> = self.stages.iter().filter(|s| s.done).cloned().collect();
        let done = out.len();
        for s in v.as_array().into_iter().flatten() {
            let text = clip(s["text"].as_str().or(s["title"].as_str()).or(s.as_str()).unwrap_or("").trim(), 200);
            ensure!(!text.is_empty(), "Every stage needs a `text`.");
            let same = |x: &&Stage| x.text.eq_ignore_ascii_case(&text);
            let old = self.stages.iter().find(same);
            if old.is_some_and(|s| s.done) {
                continue;
            }
            if s["status"] == "done" {
                ensure!(old.is_none(), "The stage \"{text}\" isn't finished by saying so. Call finish when its tasks are done: that checks it, saves it in the user's project and begins the next one.");
                continue;
            }
            ensure!(!out[done..].iter().any(|x| same(&x)), "The stage \"{text}\" is there twice.");
            let line = s["done_when"].as_str().map(|d| clip(d.trim().trim_start_matches("Done when ").trim_start_matches("done when ").trim_end_matches('.'), 500));
            out.push(Stage { done_when: line.unwrap_or_else(|| old.map(|o| o.done_when.clone()).unwrap_or_default()), look: s["look"].as_bool().unwrap_or_else(|| old.is_some_and(|o| o.look)), text, ..Default::default() });
        }
        ensure!(out.len() <= STAGES, "That's {} stages. Keep it to {STAGES} at most: put small ones together.", out.len());
        Ok((out.len() > done).then_some(out))
    }

    /// "Stage 2 of 5: Windows open. Done when Notepad shows a file."
    fn stage_line(&self) -> String {
        self.stage().map_or(String::new(), |i| {
            let s = &self.stages[i];
            format!("Stage {} of {}: {}.{}", i + 1, self.stages.len(), s.text.trim_end_matches('.'), if s.done_when.is_empty() { String::new() } else { format!(" Done when {}.", s.done_when) })
        })
    }

    /// The whole way in a few lines: what came of each finished stage, and what is still to come.
    fn road(&self) -> String {
        let now = self.stage();
        let line = |(i, s): (usize, &Stage)| {
            let when = if s.done_when.is_empty() { String::new() } else { format!(" Done when {}.", s.done_when) };
            let text = s.text.trim_end_matches('.');
            if s.done {
                let (few, many) = (s.tasks.iter().min(), s.tasks.iter().max());
                let of = match (few, many) { (Some(a), Some(b)) if a != b => format!(", tasks #{a} to #{b}"), (Some(a), _) => format!(", task #{a}"), _ => String::new() };
                format!("{}. {text} (done{of}): {}", i + 1, clip(&s.report.split_whitespace().collect::<Vec<_>>().join(" "), 300))
            } else {
                format!("{}. {text}{}.{when}", i + 1, if now == Some(i) { " (now)" } else { "" })
            }
        };
        self.stages.iter().enumerate().map(line).collect::<Vec<_>>().join("\n")
    }

    /// Ends the stage in progress. Its tasks leave the board, and with them what the next ones would only have to read again and again.
    fn end_stage(&mut self, landed: Option<Landed>) {
        let Some(i) = self.stage() else { return };
        let (cost, now) = (self.cost(), now_ms());
        let s = &mut self.stages[i];
        (s.done, s.ended, s.landed, s.report) = (true, now, landed, self.last.report.clone());
        (s.ms, s.cost) = (self.ms.saturating_sub(self.leg_ms), (cost - self.leg_cost).max(0.0));
        s.tasks = self.tasks.iter().map(|t| t.id).collect();
        (self.leg_ms, self.leg_cost) = (self.ms, cost);
    }
    fn fold(&mut self) {
        self.past.append(&mut self.tasks);
        self.claims.clear();
    }

    /// What stood in the way of the result is gone, so nobody has to do anything about it.
    fn unblocked(&mut self) {
        for w in self.wants.iter_mut().filter(|w| w.from.is_empty() && w.state == "open") {
            (w.state, w.ended) = ("gone".into(), now_ms());
        }
    }

    /// Puts something on the user's list, or finds it there.
    fn want(&mut self, from: &str, text: &str) -> u32 {
        let text = clip(text.trim(), 1500);
        if let Some(w) = self.open_wants().find(|w| w.text.eq_ignore_ascii_case(&text)) {
            return w.n;
        }
        let n = self.wants.last().map_or(1, |w| w.n + 1);
        self.wants.push(Want { n, text, from: from.into(), state: "open".into(), ts: now_ms(), ..Default::default() });
        // Old ones that are settled go first.
        while self.wants.len() > 100 {
            let Some(i) = self.wants.iter().position(|w| w.state != "open") else { break };
            self.wants.remove(i);
        }
        n
    }
    /// How many tasks one after the other still wait behind this one. The longest way decides how long everything takes.
    fn behind(&self, id: u32) -> usize {
        fn go(t: &Team, id: u32, known: &mut HashMap<u32, usize>) -> usize {
            if let Some(n) = known.get(&id) {
                return *n;
            }
            known.insert(id, 0);
            let n = t.tasks.iter().filter(|x| x.state != Step::Done && x.needs.contains(&id)).map(|x| 1 + go(t, x.id, known)).max().unwrap_or(0);
            known.insert(id, n);
            n
        }
        go(self, id, &mut HashMap::new())
    }

    /// The next task to hand out, and to whom. `free` says who can take one.
    fn next(&self, free: impl Fn(&Member) -> bool) -> Option<(String, u32)> {
        let free: Vec<&Member> = self.agents().filter(|m| m.task.is_none() && !m.leaving && !m.held && free(m)).collect();
        if free.is_empty() {
            return None;
        }
        let mut ready: Vec<&Task> = self.tasks.iter().filter(|t| self.ready(t)).collect();
        // What the user wants first, then what somebody already began, then the longest way to the goal.
        ready.sort_by_key(|t| (!t.first, t.tries == 0, std::cmp::Reverse(self.behind(t.id)), t.id));
        for t in ready {
            let here = |id: &Option<String>| id.as_ref().and_then(|id| self.agents().find(|m| m.id == *id && !m.leaving));
            if let Some(m) = here(&t.wanted) {
                match free.iter().find(|f| f.id == m.id) {
                    Some(m) => return Some((m.id.clone(), t.id)),
                    None => continue,
                }
            }
            // The one who began it knows it best. Then somebody who did what it builds on, then who did the least.
            let best = free.iter().min_by_key(|m| (t.owner.as_ref() != Some(&m.id), !m.did.last().is_some_and(|d| t.needs.contains(d)), !m.did.iter().any(|d| t.needs.contains(d)), m.did.len()))?;
            return Some((best.id.clone(), t.id));
        }
        None
    }

    fn post(&mut self, from: &str, to: &str, kind: &str, task: u32, text: &str) {
        let n = self.posts.last().map_or(1, |p| p.n + 1);
        self.posts.push(Post { n, ts: now_ms(), from: from.into(), to: to.into(), kind: kind.into(), text: clip(text.trim(), 1200), task });
        if self.posts.len() > POSTS {
            self.posts.drain(..POSTS / 4);
        }
    }

    /// Books the time a task took since it was last looked at, and ends its clock.
    fn clock_off(&mut self, id: u32) {
        if let Some(t) = self.task_mut(id) {
            if t.since > 0 {
                t.ms += (now_ms() - t.since).max(0) as u64;
                t.since = 0;
            }
        }
    }

    /// A team that stands still doesn't count the time.
    fn clocks_off(&mut self) {
        let now = now_ms();
        for x in self.tasks.iter_mut().chain([&mut self.last]).filter(|x| x.since > 0) {
            x.ms += (now - x.since).max(0) as u64;
            x.since = 0;
        }
    }

    /// The board in a few lines, for the models.
    pub fn board(&self) -> String {
        let stage = self.stage_line();
        let mut out = format!("{stage}{}{} of {} tasks done{}.", if stage.is_empty() { "" } else { "\n" }, self.done(), self.tasks.len(), if stage.is_empty() { "" } else { " in this stage" });
        // Only the newest of those that are done. All of them would be read again with every message.
        let mut done: Vec<(i64, u32)> = self.tasks.iter().filter(|t| t.state == Step::Done).map(|t| (t.ended, t.id)).collect();
        done.sort_unstable();
        let old: HashSet<u32> = if done.len() > FRESH + 4 { done[..done.len() - FRESH].iter().map(|d| d.1).collect() } else { HashSet::new() };
        if !old.is_empty() {
            out.push_str(&format!("\nDone before and accepted: {}.", ranges(old.iter().copied().collect())));
        }
        for t in self.tasks.iter().filter(|t| !old.contains(&t.id)) {
            let who = t.owner.as_ref().map(|o| self.name_of(o)).unwrap_or_default();
            let open = self.open_needs(t);
            let how = match t.state {
                Step::Done => format!("done by {who}"),
                Step::Working => format!("{who} works on it"),
                Step::Review => format!("waits for your check, by {who}"),
                Step::Stuck => format!("stuck: {}", clip(&t.note, 160)),
                Step::Open if t.user > 0 => format!("waits for the user, request {}", t.user),
                Step::Open if !open.is_empty() => format!("needs {}", open.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(", ")),
                Step::Open => "ready".into(),
            };
            out.push_str(&format!("\n#{} {} ({how})", t.id, clip(&t.title, 90)));
        }
        let free: Vec<String> = self.agents().filter(|m| m.task.is_none() && !m.leaving).map(|m| m.name.clone()).collect();
        if !free.is_empty() {
            out.push_str(&format!("\nWithout a task: {}.", free.join(", ")));
        }
        for w in self.open_wants().filter(|w| !w.from.is_empty()) {
            out.push_str(&format!("\nRequest {} to the user, still open: {}", w.n, clip(&w.text, 200)));
        }
        out
    }

    /// What a member has to know about the user's check.
    fn about_check(&self, lead: bool) -> String {
        if self.check.is_empty() {
            return String::new();
        }
        let what = if !self.git {
            "Ghost runs it by itself at the very end, before the team's work counts as finished. Run the part of it that covers your work yourself. Never make the check or its tests weaker to get a pass."
        } else if lead {
            "Ghost runs it by itself in an agent's folder before a task reaches you, and in yours before `finish` counts. So you needn't run it. It only shows what it tests: whether the work does what the task and the goal say is still yours to check. Look out for patches that make the check or its tests weaker, and send those back."
        } else {
            "Ghost runs it by itself in your folder when you call `done`, and your task only counts as handed in when it passes. Before that, run the part of it that covers your work, so you don't wait for a long run that fails. Never make the check or its tests weaker to get a pass. If it asks for something wrong, tell the orchestrator."
        };
        format!("\n\n## The team's check\n\nThis command is the check of every task:\n\n```\n{}\n```\n\n{what}", self.check)
    }

    /// Who is here, for the orchestrator.
    fn roster(&self) -> String {
        self.agents().map(|m| format!("- {}{}", m.name, if m.about.trim().is_empty() { String::new() } else { format!(": {}", clip(m.about.trim(), 300)) })).collect::<Vec<_>>().join("\n")
    }

    /// Checks a changed plan: every need has to exist, and nothing may wait for itself. `past` are the tasks of finished stages.
    fn check(tasks: &[Task], past: &[Task]) -> Result<(), String> {
        let known: HashSet<u32> = tasks.iter().chain(past).map(|t| t.id).collect();
        for t in tasks {
            if let Some(n) = t.needs.iter().find(|n| !known.contains(n)) {
                return Err(format!("#{} needs #{n}, which isn't on the board.", t.id));
            }
        }
        // Take away what needs nothing open, again and again. What stays goes round in a circle.
        let mut left: HashMap<u32, Vec<u32>> = tasks.iter().map(|t| (t.id, t.needs.clone())).collect();
        loop {
            let free: Vec<u32> = left.iter().filter(|(_, n)| n.iter().all(|n| !left.contains_key(n))).map(|(id, _)| *id).collect();
            if free.is_empty() {
                break;
            }
            free.iter().for_each(|id| drop(left.remove(id)));
        }
        if left.is_empty() {
            return Ok(());
        }
        let mut round: Vec<u32> = left.into_keys().collect();
        round.sort_unstable();
        Err(format!("These tasks wait for each other, so none could begin: {}.", round.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(", ")))
    }

    /// What the window shows. Long texts come only when a task or member is opened.
    fn view(&self, now: &HashMap<String, Now>, live: &HashMap<String, (bool, bool, u64, String, String)>, since: Option<i64>) -> Value {
        let members: Vec<Value> = self
            .members
            .iter()
            .filter(|m| !m.gone)
            .map(|m| {
                let n = now.get(&m.id).cloned().unwrap_or_default();
                let (running, asks, context, model, effort) = live.get(&m.id).cloned().unwrap_or_default();
                let state = if asks {
                    "asks"
                } else if m.leaving {
                    "leaves"
                } else if running {
                    if n.what.is_empty() { "think" } else { n.what }
                } else if m.held {
                    "held"
                } else if n.what == "rest" {
                    "rest"
                } else if n.waits {
                    "waits"
                } else {
                    "idle"
                };
                json!({"id": m.id, "name": m.name, "lead": m.lead, "hue": m.hue, "about": m.about, "model": model, "effort": effort, "state": state, "doing": if running || n.what == "rest" { n.text } else { String::new() }, "since": n.since,
                    "task": m.task, "did": m.did.len(), "cost": m.cost, "tokens": m.tokens, "context": context, "running": running})
            })
            .collect();
        let task = |t: &Task| {
            json!({"id": t.id, "title": t.title, "state": match t.state { Step::Open => if t.user == 0 && self.open_needs(t).is_empty() { "ready" } else { "waiting" }, Step::Working => "working", Step::Review => "review", Step::Done => "done", Step::Stuck => "stuck" },
                "needs": t.needs, "user": t.user, "owner": t.owner, "wanted": t.wanted, "first": t.first, "stat": t.stat, "ms": t.ms, "since": t.since, "tries": t.tries, "note": clip(&t.note, 200)})
        };
        let mut last = task(&self.last);
        if self.last.state == Step::Open {
            last["state"] = json!("waiting");
        }
        let now = self.stage();
        let stages: Vec<Value> = self.stages.iter().enumerate().map(|(i, s)| json!({"text": s.text, "done_when": s.done_when, "done": s.done, "look": s.look, "now": now == Some(i), "tasks": s.tasks.len(), "landed": s.landed, "ms": if now == Some(i) { self.ms.saturating_sub(self.leg_ms) } else { s.ms }, "cost": if now == Some(i) { (self.cost() - self.leg_cost).max(0.0) } else { s.cost }})).collect();
        // The open ones, and the last few that were settled.
        let mut wants: Vec<&Want> = self.wants.iter().rev().filter(|w| w.state != "open").take(8).collect();
        wants.extend(self.open_wants());
        wants.sort_by_key(|w| w.n);
        json!({"id": self.id, "name": self.name, "goal": self.goal, "project": self.project, "git": self.git, "state": self.state, "note": self.note, "ask": self.ask, "mode": self.mode, "limit": self.limit, "check": self.check, "created": self.created,
            "updated": self.updated, "ms": self.ms, "since": since, "cost": self.cost(), "members": members, "tasks": self.tasks.iter().map(task).collect::<Vec<_>>(), "last": last, "rules": self.rules,
            "posts": self.posts[self.posts.len().saturating_sub(SHOWN)..], "landed": self.landed, "report": self.last.report, "stages": stages, "wants": wants, "look": self.look, "first_goal": self.first_goal, "few": self.range().0, "many": self.range().1, "seen": self.seen,
            "changes": self.changes.iter().rev().take(40).map(|c| json!({"n": c.n, "ts": c.ts, "what": c.what, "who": c.who, "text": c.said(), "why": c.why, "before": clip(&c.before, 2000), "undone": c.undone})).collect::<Vec<_>>()})
    }
}

// ---- what the models are told

/// The part of the instructions that makes a session a member.
pub(crate) fn role(t: &Team, me: &str) -> String {
    let Some(m) = t.member(me) else { return String::new() };
    let place = if t.git {
        format!(
            "Your project folder is a Git worktree on its own branch. Files Git ignores, such as installed packages, build output and `.env`, aren't there, so install what you need. Something large that takes long to make again, such as a virtual machine, a data set or a toolchain, you may use where it is: commands find the original folder as `$env:GHOST_PROJECT` ({}). Others may need the same thing at that moment, so look before you take it, and change nothing else in there. Don't link folders of the original into yours, and don't commit, merge, switch branches or push: the app does that for the team.",
            t.project
        )
    } else {
        "The whole team works in the same folder, because it isn't a Git repository with a commit. A file somebody changes belongs to their task until that is accepted, and others can't edit it meanwhile. So keep to the files your work needs, and don't change files of others through commands either.".to_string()
    };
    if m.lead {
        let place = if t.git && t.state == State::Done { format!("The team's work is finished and in the user's project, and that is your folder now. Only look there and answer their questions. When they want something changed, put tasks on the board. Then the team goes to work again in copies, and your next message begins in the version it shares. {place}") } else if t.git { format!("Your folder holds the version the team shares. {place} Each task you accept is added there as one commit. After every stage, and at the end, the app brings all of it into the user's branch in {}. Never change the files of the project in that original folder.", t.project) } else { place };
        let about = if m.about.trim().is_empty() { String::new() } else { format!("\n\nThe user says how you should lead: {}", m.about.trim()) };
        return format!(
            "\n\n# Your role: you lead a team\n\n\
You are the orchestrator of a team of agents. The user gave it one goal. The agents do the work. You plan it, check it and bring it together, and you answer for the result.{about}\n\n\
{place}\n\n\
How the team works:\n\
- Look at the project only as much as you need to cut the work well, then call `team` with `plan`. The agents have nothing to do until then.\n\
- A goal that takes more than about fifteen tasks goes in stages. Call `plan` with `stages` first: the whole way from now to the finished goal, in order. Every stage ends with something that works and that the user could try, and its `done_when` says how one can tell. Put only the tasks of the stage you're in on the board, because what you learn there changes the later ones. When they're done you're asked to check the stage, and `finish` saves it: its work goes into the user's project, its tasks leave the board, and you plan the next stage in the same message. Nobody has to tell you to go on. Change the later stages whenever you learn something. The team's work ends only with the last stage.\n\
- A good task can be done and checked by one agent alone, in something like ten minutes to an hour. It says what has to be true at the end, where the work is, which limits of the user apply (in their words), and how to check it. The agent knows only its task, the team's rules and the reports of the tasks it builds on, so name files, formats and functions.\n\
- Tasks that run at the same time should touch different files. Settle first what several of them share, such as names, formats and interfaces: in `rules`, or in one early task that the others need.\n\
- Put a task in `needs` only when the other one really can't begin before. Every other one makes agents wait.\n\
- Free agents take ready tasks by themselves, the longest way to the goal first. Name an `owner` only when it matters who does it.\n\
- You're woken when a task is ready for your check, when somebody is stuck or asks you, and when the user changes the goal, the tasks or the team. Until then end your message. Don't wait, poll or build things yourself.\n\
- To check a task, `look` at it, read what matters in the patch and compare it with what the task says. Then `accept` it, or send it `back` and say exactly what has to change. For something small, accept it and put the rest into another task. Check soon, because other tasks wait for it. Run the project's own checks in your folder when several parts came together, not after each one.\n\
- The plan isn't fixed. Add, change, split or drop tasks whenever you learn something.\n\
- Fit the way of working to the goal. It may be a program, a design, a text, a study or a folder to put in order, and each needs other steps: a few drafts to choose from, research before writing, a second agent that reads or tries what the first one made, a repair for every mistake that is found. All of these are tasks that need each other, and `rules` says how everybody works.\n\
- The team itself is yours to adapt too, with `set`: add agents or let some go, give one another role, model or effort, set or improve the check, and write the goal more precisely when you know more. Do it when it helps this work: a specialist where one is needed, another agent only if there is enough that can run at the same time, a strong model for the hard parts and a cheaper one for simple ones. Without anything else, `set` shows what you have, which models there are and how many agents the user allows. Say `why`, because the user sees every change and can undo it. The goal may become clearer, never smaller than their words. The check may become better, never weaker. What it may cost, what the team may do on this computer and how many agents there may be is theirs alone.\n\
- What only the user can do, such as signing in somewhere, buying something, connecting a device, or a decision that can wait, goes on their list with `need`. Name the tasks that can't begin before it in `waits`, and let everybody work on the rest. Never ask for a password, a key or a code: say where they enter it themselves. First make sure that it really needs them.\n\
- When every task is done you're asked for the check of the whole. Try it the way the user will use it: build, run and test a program, look at a picture or a page, read a text from beginning to end. Compare it with every part of the goal. What's missing becomes a new task. When it's all there, call `finish`.\n\n\
The user can read everything and may write to you or to any agent at any time. What they say counts more than the plan. `ask` stops you until they answer, and they may be away for hours. So use it only for a decision without which nobody can go on sensibly."
        );
    }
    let about = if m.about.trim().is_empty() { String::new() } else { format!("\n\nWhat you're here for: {}", m.about.trim()) };
    format!(
        "\n\n# Your role: {name}, an agent in a team\n\n\
You are {name}. You work with other agents on one goal. The orchestrator plans the tasks and checks the results, and you do one task at a time.{about}\n\n\
{place}\n\n\
How the team works:\n\
- Do your task completely, and only that. Others work on the rest at the same moment, so leave their part alone. If you find a mistake outside of your task, tell the orchestrator instead of repairing it.\n\
- Check your work before you hand it over: run it, test it, look at it.\n\
- When it's finished, call `team` with `done` and a report. It is all that the orchestrator and the agents who build on your work get to read, so say what is there now, which names, files and formats they need, how you checked it, and what is left open. Calling it ends your task; the next one comes by itself.\n\
- If you can't go on, call `team` with `stuck` and say exactly why. Don't guess at something that decides how others work.\n\
- If you need something only the user can do, such as signing in somewhere or connecting a device, call `team` with `need` and say in `text` exactly what they have to do and where. Never ask for a password, a key or a code. Set `wait` only if your task can't be finished without it: then it goes back on the board with everything you did until they have done it, and you get another one.\n\
- With `tell` you can write to another agent or the orchestrator, for example to agree on a format. Write when it changes what they do, not to report how far you are. If you need an answer, set `answer`, go on with what doesn't depend on it, or end your message: you're woken when it comes.\n\n\
The user can read everything and may write to you at any time. What they say counts more than the task.",
        name = m.name
    )
}

/// The tool each member gets for working with the others.
pub(crate) fn definition(lead: bool) -> Value {
    let s = |d: &str| json!({"type": "string", "description": d});
    let n = |d: &str| json!({"type": "integer", "description": d});
    let tell = "tell(to, text, answer) writes to a member, \"lead\" or \"all\".";
    if lead {
        return tool("team", &format!("Lead your team.\nplan(stages, tasks, drop, rules, final) sets the stages of a long goal, and puts tasks on the board, changes them or takes them off. Send only the tasks that are new or different. look(task, paths) shows a task with its report and patch. accept(task, commit) brings its work into the shared version. back(task, text) returns it to an agent with what has to change. {tell} need(text, waits) asks the user for something only they can do, while the others go on. board shows the stages and how everything stands. set(goal, check, members, remove, why) changes the team itself. finish(report) ends the stage you're in, or the whole work if there is no other stage: it runs the team's check, saves the result in the user's project and begins the next stage."), json!({
            "action": {"type": "string", "enum": ["plan", "look", "accept", "back", "tell", "need", "board", "set", "finish"]},
            "stages": {"type": "array", "items": {"type": "object", "properties": {
                "text": s("3 to 10 words: what works at its end"),
                "done_when": s("How anybody can see that it's finished, in one sentence"),
                "look": {"type": "boolean", "description": "The team stops after it until the user has looked. Only where their taste or decision shapes everything after it"}
            }, "required": ["text", "done_when"]}, "description": "With plan, for a long goal: every stage that isn't finished yet, in order, beginning with the one you're in. Replaces the ones before. Leave it out when they stay the same"},
            "tasks": {"type": "array", "items": {"type": "object", "properties": {
                "id": n("Number of the task. Choose the next free numbers for new ones, so that they can refer to each other"),
                "title": s("3 to 8 words for the user"),
                "detail": s("The complete job"),
                "needs": {"type": "array", "items": {"type": "integer"}, "description": "Tasks that must be done before"},
                "owner": s("Name of the agent, only if it matters"),
                "first": {"type": "boolean", "description": "Goes before all others that are ready"}
            }, "required": ["id"]}},
            "drop": {"type": "array", "items": {"type": "integer"}, "description": "With plan: tasks to take off the board. With need: numbers of requests to the user that nobody needs any more"},
            "rules": s("With plan: what every agent has to know, such as interfaces, names, formats and the user's limits. Replaces the old ones"),
            "final": s("With plan: how you'll see at the end that the goal is reached, in one or two sentences. The user reads it"),
            "task": n("Number of the task"),
            "paths": {"type": "array", "items": {"type": "string"}, "description": "With look: only the patch of these files"},
            "commit": s("With accept: the commit message, in the style of the project. Default: the title"),
            "text": s("The message, what has to change, or exactly what the user has to do and where"),
            "waits": {"type": "array", "items": {"type": "integer"}, "description": "With need: tasks that can't begin before the user has done it"},
            "to": s("Name, lead or all"),
            "answer": {"type": "boolean", "description": "With tell: you need an answer"},
            "goal": s("With set: the whole goal, written more precisely. Keep everything the user asked for"),
            "check": s("With set: a PowerShell command that ends with exit code 0 when everything is right. Ghost runs it on every finished task"),
            "members": {"type": "array", "items": {"type": "object", "properties": {
                "name": s("An agent of the team to change it. A new name, or none, adds one"),
                "about": s("What it's here for and how it should work, in one to three sentences"),
                "model": s("Id of a model. Default for a new one: that of the others"),
                "effort": s("How hard it thinks")
            }}, "description": "With set: agents to add or change"},
            "remove": {"type": "array", "items": {"type": "string"}, "description": "With set: names of agents who should go. What they have begun goes back on the board"},
            "why": s("With set: the reason in one sentence, for the user"),
            "report": s("With finish: what the user has now, how you checked it and what they or the next stages should know")
        }), &["action"]);
    }
    tool("team", &format!("Work with your team.\ndone(report) hands your finished and checked task to the orchestrator. stuck(text) gives it back because you can't go on. {tell} need(text, wait) asks the user for something only they can do. board shows who works on what."), json!({
        "action": {"type": "string", "enum": ["done", "stuck", "tell", "need", "board"]},
        "report": s("With done: what is there now, what others need to know to build on it, how you checked it, and what is left open"),
        "text": s("The message, why you can't go on and what would help, or exactly what the user has to do and where"),
        "wait": {"type": "boolean", "description": "With need: your task can't be finished before"},
        "to": s("Name, lead or all"),
        "answer": {"type": "boolean", "description": "With tell: you need an answer"}
    }), &["action"])
}

/// Tools a member has no use for. The board takes the place of the orchestrator's task list, and only it asks the user.
pub(crate) fn without(lead: bool) -> &'static [&'static str] {
    if lead { &["finish", "plan"] } else { &["finish", "ask"] }
}

fn words(a: &Value, k: &str) -> String {
    a[k].as_str().unwrap_or("").trim().to_string()
}
/// Models send numbers as strings, and with the # they read.
fn number(v: &Value) -> Option<u32> {
    v.as_u64().map(|n| n as u32).or_else(|| v.as_f64().map(|n| n as u32)).or_else(|| v.as_str()?.trim().trim_start_matches('#').parse().ok())
}
fn numbers(v: &Value) -> Vec<u32> {
    v.as_array().into_iter().flatten().filter_map(number).collect()
}

/// One agent as the user set it up.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct New {
    pub name: String,
    pub model: String,
    pub effort: String,
    pub about: String,
}

/// A team as the user set it up.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Plan {
    pub project: String,
    pub goal: String,
    pub name: String,
    pub lead: New,
    pub agents: Vec<New>,
    pub mode: Option<Mode>,
    pub limit: f64,
    pub check: String,
    pub look: bool,
    pub few: u32,
    pub many: u32,
}

impl Engine {
    // ---- keeping teams

    /// Reads the teams from the disk. What worked when the app was closed now waits for the user.
    pub(crate) fn load_teams() -> HashMap<String, Arc<Desk>> {
        let mut all = HashMap::new();
        for f in std::fs::read_dir(folder()).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json")) {
            let Some(mut t) = std::fs::read(f.path()).ok().and_then(|b| serde_json::from_slice::<Team>(&b).ok()).filter(|t| !t.members.is_empty() && !t.id.is_empty()) else { continue };
            if t.state == State::Working {
                (t.state, t.note) = (State::Paused, CLOSED.into());
            }
            // The clocks ran until the team was last saved, and stood still since.
            let last = t.updated;
            t.past = std::fs::read(past_file(&t.id)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            // Ghost may have ended between the two files.
            let here: HashSet<u32> = t.tasks.iter().map(|x| x.id).collect();
            t.past.retain(|x| !here.contains(&x.id));
            for x in t.tasks.iter_mut().chain([&mut t.last]).filter(|x| x.since > 0) {
                x.ms += (last - x.since).max(0) as u64;
                x.since = 0;
            }
            all.insert(t.id.clone(), Arc::new(Desk::new(t)));
        }
        all
    }

    pub(crate) fn desk(&self, team: &str) -> anyhow::Result<Arc<Desk>> {
        self.teams.lock().unwrap().get(team).cloned().ok_or_else(|| anyhow::anyhow!("This team is no longer there."))
    }

    /// The team of a session, if it has one.
    fn desk_of(&self, l: &Live) -> Option<(Arc<Desk>, Seat)> {
        let seat = l.peek(|s| s.meta.team.clone())?;
        Some((self.desk(&seat.team).ok()?, seat))
    }

    fn desk_with(&self, session: &str) -> Option<Arc<Desk>> {
        self.teams.lock().unwrap().values().find(|d| d.team.lock().unwrap().member(session).is_some()).cloned()
    }

    /// Changes a team, saves it and tells the window.
    fn change<T>(&self, d: &Arc<Desk>, f: impl FnOnce(&mut Team) -> T) -> T {
        // The time of work so far is saved too, in case Ghost ends suddenly.
        let now = now_ms();
        let worked = d.since.lock().unwrap().as_mut().map_or(0, |from| (now - std::mem::replace(from, now)).max(0) as u64);
        let r = {
            let mut t = d.team.lock().unwrap();
            t.ms += worked;
            let r = f(&mut t);
            t.updated = now;
            if t.state != State::Working {
                t.clocks_off();
            }
            if let Ok(b) = serde_json::to_vec(&*t) {
                let _ = std::fs::create_dir_all(folder());
                let _ = write_atomic(&folder().join(format!("{}.json", t.id)), &b);
            }
            r
        };
        self.show_team(d);
        r
    }

    fn team_view(&self, d: &Desk) -> Value {
        let ids: Vec<String> = d.team.lock().unwrap().members.iter().filter(|m| !m.gone).map(|m| m.id.clone()).collect();
        let live = ids.iter().filter_map(|id| self.open(id).ok()).map(|l| (l.id.clone(), (l.is_running(), l.asks_open(), l.peek(|s| s.meta.context), l.peek(|s| s.meta.model.clone()), l.peek(|s| s.meta.effort.clone())))).collect();
        let (now, since) = (d.now.lock().unwrap().clone(), *d.since.lock().unwrap());
        d.team.lock().unwrap().view(&now, &live, since)
    }

    /// Tells the window, a moment later and once for everything that happens until then.
    fn show_team(&self, d: &Arc<Desk>) {
        if d.told.swap(true, Ordering::SeqCst) {
            return;
        }
        let (Some(me), Ok(rt)) = (self.me(), tokio::runtime::Handle::try_current()) else {
            d.told.store(false, Ordering::SeqCst);
            return;
        };
        let d = d.clone();
        rt.spawn(async move {
            tokio::time::sleep(Duration::from_millis(120)).await;
            d.told.store(false, Ordering::SeqCst);
            // It may have been deleted meanwhile.
            if me.desk(&d.id).is_ok() {
                me.emit(&d.id, Kind::Team { view: me.team_view(&d) });
            }
        });
    }

    /// Listens to what members do, for the map. Called for every event, so it has to be quick.
    pub(crate) fn team_hears(&self, e: &Event) {
        let (what, text) = match &e.kind {
            Kind::Started => ("think", String::new()),
            Kind::Reasoning { .. } => ("think", String::new()),
            Kind::Text { .. } => ("write", String::new()),
            Kind::Writing { name, .. } => ("write", match &name[..] { "edit" | "write" => "a change", "shell" => "a command", "team" => "a message", _ => "" }.to_string()),
            Kind::Running { name, args, .. } => ("run", doing(name, args)),
            Kind::Ended { .. } => ("", String::new()),
            Kind::Meta { .. } | Kind::Ask { .. } | Kind::Answered { .. } => ("same", String::new()),
            _ => return,
        };
        let Some(d) = self.desk_with(&e.session) else { return };
        let mut news = true;
        if what != "same" {
            let mut all = d.now.lock().unwrap();
            let n = all.entry(e.session.clone()).or_default();
            news = n.what != what || !text.is_empty() && n.text != text || matches!(e.kind, Kind::Started | Kind::Ended { .. });
            if news {
                // While it thinks about what came back, the last thing it ran is still what it is at.
                let keep = text.is_empty() && matches!(what, "think" | "write") && !matches!(e.kind, Kind::Started);
                (n.what, n.since) = (what, now_ms());
                if !keep {
                    n.text = text;
                }
            }
            match e.kind {
                Kind::Started => (n.turn, n.timer) = (n.turn + 1, false),
                _ => {}
            }
            let busy = all.values().any(|n| !matches!(n.what, "" | "rest"));
            drop(all);
            let mut since = d.since.lock().unwrap();
            match (busy, *since) {
                (true, None) => *since = Some(now_ms()),
                (false, Some(from)) => {
                    *since = None;
                    d.team.lock().unwrap().ms += (now_ms() - from).max(0) as u64;
                }
                _ => {}
            }
        }
        if let Kind::Meta { meta } = &e.kind {
            let over = {
                let mut t = d.team.lock().unwrap();
                if let Some(m) = t.member_mut(&e.session) {
                    news = m.cost != meta.total.cost || m.tokens[0] != meta.total.input;
                    (m.cost, m.tokens) = (meta.total.cost, [meta.total.input, meta.total.cached, meta.total.output]);
                }
                t.state == State::Working && t.limit > 0.0 && t.cost() >= t.limit
            };
            if let (true, Some(me)) = (over, self.me()) {
                let limit = d.team.lock().unwrap().limit;
                me.pause_team(&d, &format!("The team reached your spending limit of ${}. Raise it to go on.", money(limit)));
            }
        }
        if news {
            self.show_team(&d);
        }
    }

    // ---- making one

    pub async fn new_team(self: &Arc<Self>, p: Plan) -> anyhow::Result<String> {
        let goal = p.goal.trim().to_string();
        ensure!(!goal.is_empty(), "Write down what the team should reach.");
        let project = PathBuf::from(p.project.trim().trim_end_matches(['\\', '/']));
        ensure!(project.is_dir(), "{} isn’t a folder.", project.display());
        ensure!(!p.agents.is_empty(), "A team needs at least one agent.");
        ensure!(p.agents.len() <= MOST, "A team can have up to {MOST} agents.");
        let mode = match p.mode.unwrap_or(self.settings().mode) {
            Mode::Full => Mode::Full,
            _ => Mode::Auto,
        };
        let git = git::has_commit(&project).await;
        let name = Some(p.name.trim()).filter(|n| !n.is_empty()).map_or_else(|| short(&goal), |n| clip(n, 60));
        let team = Team {
            id: id("team"),
            name,
            goal,
            project: project.to_string_lossy().into(),
            git,
            mode,
            limit: p.limit.max(0.0),
            check: p.check.trim().into(),
            look: p.look,
            few: p.few.min(MOST as u32),
            many: if p.many == 0 { 0 } else { p.many.clamp(p.few.max(1), MOST as u32) },
            created: now_ms(),
            last: Task { title: "Final check".into(), ..Default::default() },
            next: 1,
            ..Default::default()
        };
        let d = Arc::new(Desk::new(team));
        self.teams.lock().unwrap().insert(d.id.clone(), d.clone());
        let lead = New { name: "Orchestrator".into(), ..p.lead };
        let made = (|| -> anyhow::Result<()> {
            self.seat(&d, &lead, true)?;
            p.agents.iter().try_for_each(|a| self.seat(&d, a, false).map(|_| ()))
        })();
        if let Err(e) = made {
            self.teams.lock().unwrap().remove(&d.id);
            return Err(e);
        }
        self.update_settings(|s| {
            let p = project.to_string_lossy().to_string();
            s.recent_projects.retain(|r| !r.eq_ignore_ascii_case(&p));
            s.recent_projects.insert(0, p);
            s.recent_projects.truncate(20);
        })?;
        let (lead, text) = self.change(&d, |t| {
            let (goal, to) = (t.goal.clone(), t.lead().id.clone());
            t.post("user", &to, "goal", 0, &goal);
            let many = t.agents().count();
            (to, format!("The user's goal for the team, in their words:\n\n{goal}\n\nYour {}:\n{}\n\nPlan the work now and put it on the board. If the goal is a long way off, set its stages first. The agents begin as soon as the first tasks are there.{}", if many == 1 { "agent".to_string() } else { format!("{many} agents") }, t.roster(), t.about_check(true)))
        });
        // A copy of a large project takes a moment, and the window shows the team meanwhile.
        let (me, team) = (self.clone(), d.id.clone());
        tokio::spawn(async move {
            let made = { let _one = d.turn.lock().await; me.place(&d, &lead).await };
            match made {
                Ok(_) => me.tell_member(&d, &lead, &with_context(&me, &lead, &text).await, true),
                Err(e) => me.pause_team(&d, &format!("The team couldn’t begin. {e}")),
            }
        });
        Ok(team)
    }

    /// Adds a member. Its copy is made when it gets its first task.
    fn seat(&self, d: &Arc<Desk>, n: &New, lead: bool) -> anyhow::Result<String> {
        let s = self.settings();
        let (team, home, mode, mut names, hue, first) = {
            let t = d.team.lock().unwrap();
            let like = t.agents().next().and_then(|m| self.open(&m.id).ok()).map(|l| l.peek(|s| (s.meta.model.clone(), s.meta.effort.clone())));
            (t.id.clone(), t.project.clone(), t.mode, t.members.iter().map(|m| m.name.to_lowercase()).collect::<HashSet<_>>(), t.members.iter().map(|m| m.hue + 1).max().unwrap_or(0), like)
        };
        names.extend(["lead", "all", "user", "orchestrator"].map(String::from));
        let mut name = clip(&n.name.replace(['#', '\n'], " ").split_whitespace().collect::<Vec<_>>().join(" "), 24);
        if lead {
            name = "Orchestrator".into();
        } else if name.is_empty() {
            name = NAMES.iter().find(|n| !names.contains(&n.to_lowercase())).map(|n| n.to_string()).unwrap_or_else(|| format!("Agent {}", names.len()));
        } else {
            ensure!(!names.contains(&name.to_lowercase()), "There is already somebody called {name} in this team.");
        }
        // Who joins later gets the model of the others, unless the user chose one.
        let (model, effort) = first.unwrap_or((s.model.clone(), s.effort.clone()));
        let meta = Meta {
            id: id("ses"),
            title: name.clone(),
            project: home.clone(),
            created: now_ms(),
            updated: now_ms(),
            model: if n.model.is_empty() { model } else { n.model.clone() },
            effort: if n.effort.is_empty() { effort } else { n.effort.clone() },
            mode,
            team: Some(Seat { team, lead, home }),
            ..Default::default()
        };
        let session = meta.id.clone();
        self.keep_session(Session::new(meta, vec![]))?;
        self.change(d, |t| t.members.push(Member { id: session.clone(), name, lead, hue, about: n.about.trim().into(), joined: now_ms(), ..Default::default() }));
        Ok(session)
    }

    /// Makes sure a member has a folder to work in. In a Git project this is its own copy, which is made when it's first needed
    /// and again when the user goes on with a team that had finished.
    async fn place(self: &Arc<Self>, d: &Arc<Desk>, session: &str) -> anyhow::Result<PathBuf> {
        let (git, home, lead, team, name) = {
            let t = d.team.lock().unwrap();
            (t.git, t.project.clone(), t.lead().id.clone(), t.name.clone(), t.member(session).map(|m| m.name.clone()).unwrap_or_default())
        };
        if !git {
            ensure!(Path::new(&home).is_dir(), "The folder {home} is no longer there.");
            return Ok(home.into());
        }
        let l = self.open(session)?;
        if let Some(c) = l.peek(|s| s.meta.copy.clone()).filter(|c| Path::new(&c.root).join(".git").exists()) {
            return Ok(c.root.into());
        }
        let of = if session == lead { PathBuf::from(&home) } else { Box::pin(self.place(d, &lead)).await.map(|_| ())?; PathBuf::from(self.open(&lead)?.peek(|s| s.meta.project.clone())) };
        let (inside, copy) = git::copy_add(&git::copies(), &of, &if session == lead { format!("team {team}") } else { format!("{name} {team}") }).await?;
        let root = copy.root.clone();
        l.with(|s| {
            (s.meta.project, s.meta.copy) = (inside.to_string_lossy().into(), Some(copy));
            // The instructions name the folder.
            s.meta.system.clear();
        });
        Ok(root.into())
    }

    /// Before a member's turn: its folder has to be there.
    pub(crate) async fn team_place(self: &Arc<Self>, l: &Arc<Live>) -> anyhow::Result<()> {
        let Some((d, _)) = self.desk_of(l) else { bail!("The team of this agent is no longer there.") };
        if l.peek(|s| s.meta.copy.as_ref().is_some_and(|c| Path::new(&c.root).join(".git").exists())) {
            return Ok(());
        }
        // Afterwards there is only the project itself, and questions about the result can be answered there.
        if { let t = d.team.lock().unwrap(); !t.git || t.state == State::Done } {
            return Ok(());
        }
        let _one = d.turn.lock().await;
        self.place(&d, &l.id).await.map(|_| ())
    }

    /// The instructions and tools of a member.
    pub(crate) fn team_role(&self, l: &Live) -> Option<(String, Value, &'static [&'static str])> {
        let (d, seat) = self.desk_of(l)?;
        let t = d.team.lock().unwrap();
        Some((role(&t, &l.id), definition(seat.lead), without(seat.lead)))
    }

    /// What has to survive when a member's conversation is condensed.
    pub(crate) fn team_section(&self, l: &Live) -> String {
        let Some((d, seat)) = self.desk_of(l) else { return String::new() };
        let t = d.team.lock().unwrap();
        let rules = if t.rules.trim().is_empty() { String::new() } else { format!("\n\n## The team's rules\n\n{}", t.rules.trim()) };
        if seat.lead {
            let road = if t.stages.is_empty() { String::new() } else { format!("\n\n## The stages\n\n{}", t.road()) };
            return format!("\n\n## The user's goal, word for word\n\n{}{rules}{}{road}\n\n## The board as it is now\n\n{}", t.whole_goal(), t.about_check(true), t.board());
        }
        let task = t.member(&l.id).and_then(|m| t.task(m.task?)).map(|x| format!("\n\n## Your task, word for word\n\n#{} {}\n\n{}", x.id, x.title, x.detail)).unwrap_or_default();
        format!("{task}{rules}{}", t.about_check(false))
    }

    // ---- messages

    /// Puts something into a member's mail. It reads it with its next step. `wake` starts it when it does nothing.
    fn tell_member(self: &Arc<Self>, d: &Arc<Desk>, session: &str, text: &str, wake: bool) {
        let Ok(l) = self.open(session) else { return };
        l.mail(text, wake);
        if let Some(n) = d.now.lock().unwrap().get_mut(session) {
            n.waits = false;
        }
        if wake && self.team_awake(&l) && !l.is_running() {
            self.wake(&l);
        }
    }

    /// Whether mail may start a member by itself.
    pub(crate) fn team_awake(&self, l: &Live) -> bool {
        let Some((d, _)) = self.desk_of(l) else { return false };
        let rests = d.now.lock().unwrap().get(&l.id).is_some_and(|n| n.what == "rest" && n.timer);
        let t = d.team.lock().unwrap();
        !self.updating.load(Ordering::SeqCst) && !rests && t.state == State::Working && t.member(&l.id).is_some_and(|m| !m.held && !m.gone && !m.leaving)
    }

    /// Wakes a member after a while, unless it has started before.
    fn team_later(self: &Arc<Self>, d: &Arc<Desk>, session: &str, secs: u64, text: String) {
        let turn = {
            let mut all = d.now.lock().unwrap();
            let n = all.entry(session.into()).or_default();
            n.timer = true;
            n.turn
        };
        let (me, d, session) = (self.clone(), d.clone(), session.to_string());
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(secs)).await;
            {
                let mut all = d.now.lock().unwrap();
                let Some(n) = all.get_mut(&session).filter(|n| n.turn == turn && n.timer) else { return };
                n.timer = false;
                if n.what == "rest" {
                    (n.what, n.text) = ("", String::new());
                }
            }
            me.tell_member(&d, &session, &text, true);
            me.team_step(&d);
        });
    }

    fn find_member(t: &Team, name: &str) -> Option<String> {
        let name = name.trim().trim_start_matches('@').to_lowercase();
        if matches!(&name[..], "lead" | "orchestrator") {
            return Some(t.lead().id.clone());
        }
        t.members.iter().find(|m| !m.gone && m.name.to_lowercase() == name).map(|m| m.id.clone())
    }

    // ---- the work

    /// Looks at the board and does what follows from it: hands out tasks, or wakes the orchestrator.
    pub(crate) fn team_step(self: &Arc<Self>, d: &Arc<Desk>) {
        let (me, d) = (self.clone(), d.clone());
        tokio::spawn(async move {
            let _one = d.turn.lock().await;
            loop {
                if me.updating.load(Ordering::SeqCst) || d.team.lock().unwrap().state != State::Working {
                    return;
                }
                let next = {
                    let now = d.now.lock().unwrap();
                    let t = d.team.lock().unwrap();
                    t.next(|m| !now.get(&m.id).is_some_and(|n| n.timer) && me.open(&m.id).is_ok_and(|l| !l.is_running()))
                };
                let Some((who, task)) = next else { break };
                if let Err(e) = me.hand_out(&d, &who, task).await {
                    me.change(&d, |t| {
                        if let Some(x) = t.task_mut(task) {
                            x.state = Step::Open;
                        }
                        if let Some(m) = t.member_mut(&who) {
                            m.task = None;
                        }
                        t.clock_off(task);
                    });
                    me.pause_team(&d, &format!("#{task} couldn’t be handed out. {e}"));
                    return;
                }
            }
            me.look_at_lead(&d);
        });
    }

    /// Gives a task to an agent: its copy gets the newest shared version, or what somebody already did, and it begins.
    async fn hand_out(self: &Arc<Self>, d: &Arc<Desk>, who: &str, id: u32) -> anyhow::Result<()> {
        let (git, lead, task, again) = self.change(d, |t| {
            let again = t.member(who).is_some_and(|m| m.did.last() == Some(&id));
            let Some(x) = t.task_mut(id) else { bail!("It is no longer on the board.") };
            (x.state, x.owner, x.since) = (Step::Working, Some(who.into()), now_ms());
            x.tries += 1;
            if x.begun == 0 {
                x.begun = now_ms();
            }
            let task = x.clone();
            let lead = t.lead().id.clone();
            if let Some(m) = t.member_mut(who) {
                m.task = Some(id);
            }
            t.post(&lead, who, "give", id, &task.title);
            Ok((t.git, lead, task, again))
        })?;
        let l = self.open(who)?;
        let mut both = vec![];
        if git {
            let root = self.place(d, who).await?;
            let shared = self.place(d, &lead).await?;
            l.shells.kill_all();
            // Something it did without a task. It was never asked for, but it isn't thrown away without a trace either.
            let left = git::keep_all(&root, "Left over").await?;
            git::name_state(&root, &format!("{}/left-{}", d.id, &who[who.len().saturating_sub(6)..]), &left).await?;
            let newest = git::head(&shared).await?;
            git::go_to(&root, task.from.as_deref().unwrap_or(&newest)).await?;
            if task.from.is_some() {
                both = git::catch_up(&root, &newest).await?;
            }
        }
        // A new task doesn't need what was said about the last one. Less to read is quicker, cheaper and clearer.
        if !again && l.peek(|s| s.meta.context) > LONG {
            let text = {
                let t = d.team.lock().unwrap();
                let did: Vec<String> = t.member(who).into_iter().flat_map(|m| &m.did).rev().take(6).filter_map(|n| t.task(*n)).map(|x| format!("- #{} {}: {}", x.id, x.title, clip(&x.report.split_whitespace().collect::<Vec<_>>().join(" "), 500))).collect();
                format!("You have finished your tasks so far, and the next one follows.{}", if did.is_empty() { String::new() } else { format!(" What you did, newest first:\n\n{}", did.join("\n")) })
            };
            self.begin_fresh(&l, text);
        }
        let text = {
            let t = d.team.lock().unwrap();
            let mut text = format!("Your task is #{id}: {}\n\n{}", task.title, task.detail.trim());
            if !task.note.trim().is_empty() {
                text.push_str(&format!("\n\n## Before you begin\n\n{}", task.note.trim()));
            }
            if !both.is_empty() {
                text.push_str(&format!("\n\nThe newest shared version was merged into your copy. In these files both sides changed the same lines, so they hold conflict marks. Bring both together first, so that nothing of either is lost:\n{}", both.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")));
            }
            let needs: Vec<String> = task.needs.iter().filter_map(|n| t.task(*n)).map(|x| format!("### #{} {} ({})\n\n{}", x.id, x.title, x.owner.as_ref().map(|o| t.name_of(o)).unwrap_or_default(), clip(x.report.trim(), 3000))).collect();
            if !needs.is_empty() {
                text.push_str(&format!("\n\n## What you build on\n\n{}", needs.join("\n\n")));
            }
            if !t.rules.trim().is_empty() {
                text.push_str(&format!("\n\n## The team's rules\n\n{}", t.rules.trim()));
            }
            text.push_str(&t.about_check(false));
            let others: Vec<String> = t.tasks.iter().filter(|x| x.state == Step::Working && x.id != id).map(|x| format!("- {}: #{} {}", x.owner.as_ref().map(|o| t.name_of(o)).unwrap_or_default(), x.id, x.title)).collect();
            if !others.is_empty() {
                text.push_str(&format!("\n\n## At the same time\n\n{}", others.join("\n")));
            }
            text.push_str(&format!("\n\n## The goal it's part of\n\n{}", clip(&t.goal, 1500)));
            if t.stage().is_some() {
                text.push_str(&format!("\n\nThe team is in this stage of it now. {}", t.stage_line()));
            }
            text
        };
        {
            let mut all = d.now.lock().unwrap();
            let n = all.entry(who.into()).or_default();
            (n.idle, n.fails) = (0, 0);
        }
        let text = with_context(self, who, &text).await;
        self.tell_member(d, who, &text, true);
        Ok(())
    }

    /// When no agent can do anything: is it the end, or does the plan need help?
    fn look_at_lead(self: &Arc<Self>, d: &Arc<Desk>) {
        let busy = {
            let now = d.now.lock().unwrap();
            let t = d.team.lock().unwrap();
            // Whoever the user stopped in the middle of a task waits for them, and the others can't help that.
            t.state != State::Working || t.members.iter().any(|m| !m.gone && (m.held && (m.task.is_some() || m.lead) || now.get(&m.id).is_some_and(|n| n.timer) || self.open(&m.id).is_ok_and(|l| l.is_running())))
        };
        if busy {
            return;
        }
        let again = {
            let mut q = d.quiet.lock().unwrap();
            *q += 1;
            *q
        };
        let (lead, agents) = { let t = d.team.lock().unwrap(); (t.lead().id.clone(), t.agents().count()) };
        if again > QUIET {
            let said = self.open(&lead).ok().and_then(|l| l.peek(|s| s.entries.iter().rev().find_map(|e| if let Entry::Assistant { text, .. } = e { Some(text.clone()).filter(|t| !t.trim().is_empty()) } else { None }))).unwrap_or_default();
            *d.quiet.lock().unwrap() = 0;
            return self.pause_team(d, &format!("The team doesn’t get any further. {}", if said.is_empty() { "Write to the orchestrator what it should do.".into() } else { format!("The orchestrator says: {}", clip(&said.split_whitespace().collect::<Vec<_>>().join(" "), 400)) }));
        }
        let (end, user) = { let t = d.team.lock().unwrap(); (t.all_done(), t.waits_for_user()) };
        let text = if user && agents > 0 {
            let asked = { let t = d.team.lock().unwrap(); t.open_wants().filter(|w| t.tasks.iter().any(|x| x.user == w.n)).map(|w| w.text.clone()).collect::<Vec<_>>() };
            if again > 1 {
                return self.pause_team(d, &format!("{WAITS} {}", asked.join("\n")));
            }
            format!("Everything that's left on the board waits for something only the user can do. They know of it, but may be away for hours. Is there work that doesn't depend on it? Then plan it now. Tasks that wait can also move to a later stage: take them off the board here and plan them again there. If there's really nothing else, end your message. The team then rests until the user has done it.\n\n{}", d.team.lock().unwrap().board())
        } else if end {
            let first = self.change(d, |t| std::mem::replace(&mut t.last.state, Step::Working) != Step::Working && { t.last.since = now_ms(); t.last.owner = Some(t.lead().id.clone()); true });
            let t = d.team.lock().unwrap();
            if first && t.goes_on() {
                format!("Every task of this stage is done, so check the stage now. Your folder holds everything together.\n\n{}\n\nTry it the way the user will use it: run and test a program, look at a picture or a page, read a text from beginning to end. If something is missing for this stage, put it on the board as a new task. What can wait belongs to a later stage. If it does what it should, call team with finish. That saves the stage in the user's project, and you go on with the next one.", t.stage_line())
            } else if first {
                format!("Every task on the board is done, so this is the final check. Your folder holds everything together. Try the whole the way the user will use it: build, run and test a program, look at a picture or a page, read a text from beginning to end. Compare it with each part of the goal:\n\n{}{}\n\nIf something is missing or wrong, put it on the board as a new task. If it's all there, call team with finish.", t.whole_goal(), if t.last.detail.is_empty() { String::new() } else { format!("\n\nYou said the goal is reached when: {}", t.last.detail) })
            } else {
                format!("The final check isn't finished yet. Go on with it. If something is missing, put it on the board. If everything is there, call team with finish, because only that brings the result to the user{}.", if t.goes_on() { " and begins the next stage" } else { "" })
            }
        } else if d.team.lock().unwrap().tasks.is_empty() {
            let t = d.team.lock().unwrap();
            format!("There is no task on the board yet, so nobody works. Call team with plan now.{}{}", if t.stages.is_empty() { "" } else { " You're here: " }, t.stage_line())
        } else if agents == 0 {
            return self.pause_team(d, "There is no agent left in the team. Add one to go on.");
        } else {
            format!("Nobody works at the moment, and no task can begin. Look at the board and decide what has to happen: check what waits for you, change what is stuck, or drop what nobody needs.\n\n{}", d.team.lock().unwrap().board())
        };
        self.tell_member(d, &lead, &text, true);
    }

    /// Something on the board moved.
    fn moved(d: &Desk) {
        *d.quiet.lock().unwrap() = 0;
    }

    /// A member's turn has ended.
    pub(crate) async fn team_ended(self: Arc<Self>, l: Arc<Live>) {
        let Some((d, seat)) = self.desk_of(&l) else { return };
        // It only made room for an update and goes on afterwards.
        if self.updating.load(Ordering::SeqCst) {
            return;
        }
        let stopped = l.was_stopped();
        let (state, leaving, task) = self.change(&d, |t| {
            let state = t.state;
            let Some(m) = t.member_mut(&l.id) else { return (state, false, None) };
            m.held = stopped && !m.leaving;
            (state, m.leaving, m.task)
        });
        if leaving {
            self.leave(&d, &l.id).await;
            return;
        }
        if state == State::Done {
            return self.tidy(&d).await;
        }
        if state != State::Working || stopped {
            return;
        }
        if l.is_running() {
            return;
        }
        let (calls, error) = l.last_calls();
        if let Some(e) = error {
            let fails = {
                let mut all = d.now.lock().unwrap();
                let n = all.entry(l.id.clone()).or_default();
                n.fails += 1;
                (n.what, n.text, n.since) = ("rest", clip(&e, 200), now_ms());
                n.fails
            };
            let name = d.team.lock().unwrap().name_of(&l.id);
            if crate::engine::hopeless(&e) || fails > 14 {
                return self.pause_team(&d, &format!("{name} can’t go on. {e}"));
            }
            // It repeated itself. That needs another idea, not another try.
            let (secs, text) = if e.starts_with("Ghost stopped the run") {
                if fails > 2 && !seat.lead {
                    if let Some(id) = task {
                        self.give_up(&d, &l, id, &format!("It repeated the same step again and again. {}", last_words(&l))).await;
                        return self.team_step(&d);
                    }
                }
                (1, "You repeated the same step with the same result, so the app stopped you. Write down what you know, then try a really different way. If there is none, say so to the team.".to_string())
            } else {
                (REST[(fails as usize - 1).min(REST.len() - 1)], "The connection to the model failed for a while. Your last step may be incomplete, so check where you were and go on.".to_string())
            };
            self.show_team(&d);
            return self.team_later(&d, &l.id, secs, text);
        }
        let (idle, waits) = {
            let mut all = d.now.lock().unwrap();
            let n = all.entry(l.id.clone()).or_default();
            n.fails = 0;
            n.idle = if calls > 0 { 0 } else { n.idle + 1 };
            (n.idle, n.waits)
        };
        if let Some(id) = task.filter(|_| !seat.lead) {
            let open = format!("Your task #{id} is still open. Go on with it. When it's finished and checked, call team with done. If you can't go on, call it with stuck.");
            if waits {
                // The answer wakes it. If none comes, it has to decide.
                return self.team_later(&d, &l.id, 900, format!("Nobody has answered yet. Decide it yourself if you can, and say so in your report. {open}"));
            }
            if l.shells.all().iter().any(|p| p.running()) && idle < 3 {
                // It's told when its command ends. A server never does.
                return self.team_later(&d, &l.id, 300, open);
            }
            if idle >= 3 {
                self.give_up(&d, &l, id, &format!("It stopped three times without doing anything. {}", last_words(&l))).await;
            } else {
                return self.tell_member(&d, &l.id, &open, true);
            }
        }
        self.team_step(&d);
    }

    /// Takes a task from an agent that gets nowhere with it, and keeps what it did.
    async fn give_up(self: &Arc<Self>, d: &Arc<Desk>, l: &Arc<Live>, id: u32, why: &str) {
        let from = self.keep_work(d, &l.id, id).await;
        let (lead, text) = self.change(d, |t| {
            t.clock_off(id);
            let name = t.name_of(&l.id);
            if let Some(x) = t.task_mut(id) {
                (x.state, x.note) = (Step::Stuck, clip(why.trim(), 3000));
                x.from = from.or(x.from.take());
            }
            if let Some(m) = t.member_mut(&l.id) {
                m.task = None;
            }
            let lead = t.lead().id.clone();
            t.post(&l.id, &lead, "stuck", id, why);
            let title = t.task(id).map(|x| x.title.clone()).unwrap_or_default();
            (lead, format!("#{id} \"{title}\" is stuck. {name} says: {}\n\nWhat was done so far is kept. Change the task with plan so that it can be done, and it goes back on the board. Or send it back with advice, split it, or drop it.\n\n{}", clip(why.trim(), 3000), t.board()))
        });
        Self::moved(d);
        self.tell_member(d, &lead, &text, true);
    }

    /// Keeps what is in an agent's copy as the state of a task, so that anybody can go on from there.
    async fn keep_work(self: &Arc<Self>, d: &Arc<Desk>, who: &str, id: u32) -> Option<String> {
        if !d.team.lock().unwrap().git {
            return None;
        }
        let root = self.open(who).ok()?.peek(|s| s.meta.copy.clone())?.root;
        let root = Path::new(&root);
        let state = git::keep_all(root, &format!("#{id}, not finished")).await.ok()?;
        git::name_state(root, &format!("{}/{id}", d.id), &state).await.ok()?;
        Some(state)
    }

    /// An agent goes. What it was working on goes back on the board with everything it has done.
    async fn leave(self: &Arc<Self>, d: &Arc<Desk>, who: &str) {
        {
            let _one = d.turn.lock().await;
            let Ok(l) = self.open(who) else { return };
            l.shells.kill_all();
            let task = d.team.lock().unwrap().member(who).and_then(|m| m.task);
            let from = match task {
                Some(id) => self.keep_work(d, who, id).await,
                None => None,
            };
            let said = last_words(&l);
            let (lead, text) = self.change(d, |t| {
                let name = t.name_of(who);
                if let Some(id) = task {
                    t.clock_off(id);
                    if let Some(x) = t.task_mut(id) {
                        x.state = Step::Open;
                        x.from = from.or(x.from.take());
                        x.note = format!("{}{name} began this task and left the team before it was finished. What they did is already in your folder. Look at it first, then go on from there. {said}", if x.note.is_empty() { String::new() } else { format!("{}\n\n", x.note) });
                    }
                }
                for x in t.tasks.iter_mut().filter(|x| x.wanted.as_deref() == Some(who)) {
                    x.wanted = None;
                }
                if let Some(m) = t.member_mut(who) {
                    (m.gone, m.leaving, m.held, m.task) = (true, false, false, None);
                }
                let lead = t.lead().id.clone();
                t.post(who, &lead, "leave", task.unwrap_or(0), &format!("{name} left the team."));
                let own = t.changes.iter().any(|c| c.what == "remove" && c.who == who && !c.undone);
                (lead, format!("{}{}\n\n{}", if own { format!("{name} has left the team, as you wanted.") } else { format!("The user took {name} out of the team.") }, task.map(|id| format!(" #{id} is back on the board with what {name} had done, and the next free agent goes on with it. If it should be cut differently now, change it with plan.")).unwrap_or_default(), t.board()))
            });
            Self::moved(d);
            self.drop_place(&l).await;
            self.tell_member(d, &lead, &text, task.is_some());
        }
        self.team_step(d);
    }

    /// Deletes a member's copy. The chat stays.
    async fn drop_place(self: &Arc<Self>, l: &Arc<Live>) {
        let (Some(c), home) = l.peek(|s| (s.meta.copy.clone(), s.meta.team.as_ref().map(|t| t.home.clone()).unwrap_or_default())) else { return };
        l.shells.kill_all();
        self.leave_folder(Path::new(&c.root)).await;
        if git::copy_remove(&git::copies(), &c).await.is_ok() {
            if l.peek(|s| s.meta.team.as_ref().is_some_and(|t| !t.lead)) {
                git::drop_branch(Path::new(&home), &c.branch).await;
            }
            l.with(|s| {
                (s.meta.copy, s.meta.project) = (None, home);
                s.meta.unfinished = None;
                s.meta.system.clear();
            });
        }
    }

    /// After the work has arrived in the project, the copies aren't needed any more.
    async fn tidy(self: &Arc<Self>, d: &Arc<Desk>) {
        let _one = d.turn.lock().await;
        let (ids, project) = { let t = d.team.lock().unwrap(); (t.members.iter().rev().map(|m| m.id.clone()).collect::<Vec<_>>(), t.project.clone()) };
        let all: Vec<Arc<Live>> = ids.iter().filter_map(|id| self.open(id).ok()).collect();
        if d.team.lock().unwrap().state != State::Done || all.iter().any(|l| l.is_running()) {
            return;
        }
        // The orchestrator's comes last, because the others were made from it.
        for l in all {
            self.drop_place(&l).await;
        }
        git::drop_states(Path::new(&project), &d.id).await;
    }

    // ---- pausing and going on

    /// Brings everybody to a safe point.
    fn pause_team(self: &Arc<Self>, d: &Arc<Desk>, why: &str) {
        let ids: Vec<String> = self.change(d, |t| {
            if t.state == State::Working {
                (t.state, t.note) = (State::Paused, why.into());
            }
            t.members.iter().filter(|m| !m.gone).map(|m| m.id.clone()).collect()
        });
        for id in &ids {
            let _ = self.wind_down(id, true);
        }
        // The user may be somewhere else, and this stands still until they come back.
        if !why.is_empty() && why != PAUSED {
            let (lead, name) = { let t = d.team.lock().unwrap(); (t.lead().id.clone(), t.name.clone()) };
            self.emit(&lead, Kind::Told { title: format!("The team “{name}” needs you"), text: why.into() });
        }
    }

    /// Everybody goes on where they were. `what` says what happened meanwhile.
    fn go_team(self: &Arc<Self>, d: &Arc<Desk>, what: &str) -> anyhow::Result<()> {
        let (lead, work) = self.change(d, |t| {
            ensure!(t.limit <= 0.0 || t.cost() < t.limit, "The team has used ${} of your limit of ${}. Raise the limit first.", money(t.cost()), money(t.limit));
            (t.state, t.ask) = (State::Working, None);
            t.note.clear();
            for m in &mut t.members {
                m.held = false;
            }
            let now = now_ms();
            let work: Vec<(String, u32)> = t.agents().filter_map(|m| Some((m.id.clone(), m.task?))).collect();
            for (_, id) in &work {
                if let Some(x) = t.task_mut(*id) {
                    x.since = now;
                }
            }
            if t.last.state == Step::Working {
                t.last.since = now;
            }
            Ok((t.lead().id.clone(), work))
        })?;
        Self::moved(d);
        d.now.lock().unwrap().values_mut().for_each(|n| (n.fails, n.idle, n.timer, n.what) = (0, 0, false, if n.what == "rest" { "" } else { n.what }));
        for (who, id) in work {
            // Somebody who was asked to stop a moment ago simply doesn't.
            let _ = self.wind_down(&who, false);
            if self.open(&who).is_ok_and(|l| !l.is_running()) {
                self.tell_member(d, &who, &format!("{what} Go on with your task #{id} exactly where you stopped."), true);
            }
        }
        let _ = self.wind_down(&lead, false);
        let l = self.open(&lead)?;
        let (waits, text) = {
            let t = d.team.lock().unwrap();
            (t.tasks.is_empty() || t.last.state == Step::Working || t.tasks.iter().any(|x| matches!(x.state, Step::Review | Step::Stuck)), format!("{what} This is the board now:\n\n{}\n\nGo on leading the team.", t.board()))
        };
        if !l.is_running() && (waits || l.has_team_mail()) {
            self.tell_member(d, &lead, &text, true);
        } else if { let t = d.team.lock().unwrap(); t.stages.is_empty() && !t.tasks.is_empty() } {
            // For teams that began before there were stages, or whose goal turned out to be larger.
            self.tell_member(d, &lead, "If the way to the goal is still long, cut the rest of it into stages with plan. Then the work is saved in the user's project after each of them, and the team goes on by itself.", false);
        }
        self.team_step(d);
        Ok(())
    }

    /// Who worked when an update began, to go on after it.
    pub(crate) fn teams_working(&self) -> Vec<String> {
        self.teams.lock().unwrap().values().filter(|d| d.team.lock().unwrap().state == State::Working).map(|d| d.id.clone()).collect()
    }

    pub(crate) fn teams_go_on(self: &Arc<Self>, ids: &[String], what: &str) {
        for d in ids.iter().filter_map(|id| self.desk(id).ok()) {
            let _ = self.go_team(&d, what);
        }
    }

    // ---- the team's tool

    pub(crate) async fn team_tool(self: Arc<Self>, c: &Ctx, a: &Value) -> Output {
        let Some((d, seat)) = self.desk_of(&c.live) else { return Output::fail("You aren't in a team.") };
        let r = match (a["action"].as_str().unwrap_or(""), seat.lead) {
            ("plan", true) => self.plan_board(&d, a),
            ("look", true) => self.look_at(&d, a).await,
            ("accept", true) => self.accept(&d, a).await,
            ("back", true) => self.send_back(&d, a),
            ("finish", true) => self.finish_team(&d, c, a).await,
            ("done", false) => self.hand_in(&d, c, a).await,
            ("stuck", false) => self.stuck(&d, &c.live, a).await,
            ("tell", _) => self.tell(&d, &c.live.id, a),
            ("set", true) => self.reshape(&d, c, a).await,
            ("need", _) => self.need(&d, &c.live, a, seat.lead).await,
            ("board", lead) => {
                let t = d.team.lock().unwrap();
                Ok(if lead && !t.stages.is_empty() { format!("{}\n\n{}", t.road(), t.board()) } else { t.board() })
            }
            (x, _) => Err(anyhow::anyhow!("There is no action \"{x}\" for you.")),
        };
        let view = json!({"team": a["action"], "task": a["task"]});
        match r {
            Ok(t) => Output::ok(t).view(view),
            Err(e) => Output::fail(e.to_string()).view(view),
        }
    }

    fn tell(self: &Arc<Self>, d: &Arc<Desk>, from: &str, a: &Value) -> anyhow::Result<String> {
        let (text, to, answer) = (words(a, "text"), words(a, "to"), a["answer"] == true || a["answer"] == "true");
        ensure!(!text.is_empty(), "`text` is missing.");
        let (ids, name) = {
            let t = d.team.lock().unwrap();
            let ids: Vec<String> = if to.eq_ignore_ascii_case("all") { t.members.iter().filter(|m| !m.gone && m.id != from).map(|m| m.id.clone()).collect() } else { Self::find_member(&t, &to).into_iter().collect() };
            ensure!(!ids.is_empty(), "There is nobody called \"{to}\". In the team are: {}.", t.members.iter().filter(|m| !m.gone).map(|m| m.name.clone()).collect::<Vec<_>>().join(", "));
            ensure!(ids != [from.to_string()], "That's you.");
            (ids, t.name_of(from))
        };
        self.change(d, |t| t.post(from, if ids.len() > 1 { "all" } else { &ids[0] }, if answer { "ask" } else { "say" }, 0, &text));
        for id in &ids {
            let lead = d.team.lock().unwrap().member(id).is_some_and(|m| m.lead);
            // Who has nothing to do is only woken when somebody needs them, except for the orchestrator, who decides what follows from it.
            self.tell_member(d, id, &format!("{name} writes to {}: {text}{}", if ids.len() > 1 { "everybody" } else { "you" }, if answer { format!("\n{name} needs your answer. Give it with team tell.") } else { String::new() }), answer || lead);
        }
        if answer {
            d.now.lock().unwrap().entry(from.into()).or_default().waits = true;
            return Ok("Sent. Go on with what doesn't depend on the answer. If there is nothing, end your message: you're woken when it comes.".into());
        }
        Ok("Sent.".into())
    }

    /// Somebody needs the user's hands. It goes on their list, and only the tasks that depend on it wait.
    async fn need(self: &Arc<Self>, d: &Arc<Desk>, l: &Arc<Live>, a: &Value, lead: bool) -> anyhow::Result<String> {
        let (text, gone, who) = (words(a, "text"), if lead { numbers(&a["drop"]) } else { vec![] }, l.id.clone());
        ensure!(!text.is_empty() || !gone.is_empty(), "Say in `text` exactly what the user has to do, and where.");
        if !gone.is_empty() {
            self.change(d, |t| {
                for w in t.wants.iter_mut().filter(|w| w.state == "open" && gone.contains(&w.n)) {
                    (w.state, w.ended) = ("gone".into(), now_ms());
                }
                t.tasks.iter_mut().filter(|x| gone.contains(&x.user)).for_each(|x| x.user = 0);
            });
            Self::moved(d);
            self.team_step(d);
            if text.is_empty() {
                return Ok(format!("Taken off the user's list. Tasks that waited for it can begin.\n\n{}", d.team.lock().unwrap().board()));
            }
        }
        let waits = a["wait"] == true || a["wait"] == "true";
        let mine = d.team.lock().unwrap().member(&who).and_then(|m| m.task).filter(|_| waits && !lead);
        let from = match mine {
            Some(id) => self.keep_work(d, &who, id).await,
            None => None,
        };
        let (n, name, to, team) = self.change(d, |t| {
            let blocked = if lead { numbers(&a["waits"]) } else { vec![] };
            for id in &blocked {
                let x = t.tasks.iter().find(|x| x.id == *id).ok_or_else(|| anyhow::anyhow!("There is no #{id} on the board."))?;
                ensure!(matches!(x.state, Step::Open | Step::Stuck), "#{id} can't wait for the user, because somebody works on it already, or it's done.");
            }
            let n = t.want(&who, &text);
            for x in t.tasks.iter_mut().filter(|x| blocked.contains(&x.id)) {
                (x.state, x.user) = (Step::Open, n);
            }
            let (name, to) = (t.name_of(&who), t.lead().id.clone());
            if let Some(id) = mine {
                t.clock_off(id);
                if let Some(x) = t.task_mut(id) {
                    (x.state, x.user) = (Step::Open, n);
                    x.from = from.or(x.from.take());
                    x.note = format!("{name} began this task and then needed the user: {text}\nWhat was done so far is already in your folder. Look at it first, then go on from there. {}", last_words(l));
                }
                if let Some(m) = t.member_mut(&who) {
                    m.task = None;
                }
            }
            t.post(&who, "user", "need", mine.unwrap_or(0), &text);
            anyhow::Ok((n, name, to, t.name.clone()))
        })?;
        Self::moved(d);
        self.emit(&to, Kind::Told { title: format!("The team “{team}” needs you"), text: text.clone() });
        if !lead {
            self.tell_member(d, &to, &format!("{name} asked the user for something only they can do (request {n}): {text}{}", mine.map(|id| format!("\n#{id} waits for it, and {name} takes another task meanwhile.")).unwrap_or_default()), false);
        }
        if let Some(id) = mine {
            l.end_turn();
            self.team_step(d);
            return Ok(format!("The user was asked (request {n}). #{id} waits for it on the board, with everything you did. Your next task comes by itself."));
        }
        self.team_step(d);
        Ok(format!("It's on the user's list as request {n}. You hear of it when they have done it. Go on with everything that doesn't depend on it."))
    }

    /// The user did what somebody asked for, or says that they won't.
    fn settle(self: &Arc<Self>, d: &Arc<Desk>, n: u32, text: &str, no: bool) -> anyhow::Result<()> {
        let (lead, from, said, free, paused) = self.change(d, |t| {
            let w = t.wants.iter_mut().find(|w| w.n == n && w.state == "open").ok_or_else(|| anyhow::anyhow!("This is settled already."))?;
            (w.state, w.answer, w.ended) = (if no { "no" } else { "done" }.into(), clip(text.trim(), 3000), now_ms());
            let w = w.clone();
            let said = format!("{}: {}{}", if no { "The user says no to what they were asked for" } else { "The user has done what they were asked for" }, w.text, if w.answer.is_empty() { String::new() } else { format!("\nThey write: {}", w.answer) });
            let mut free = vec![];
            for x in t.tasks.iter_mut().filter(|x| x.user == n) {
                x.user = 0;
                free.push(x.id);
                x.note = if x.note.is_empty() || no { said.clone() } else { format!("{}\n\n{said}", x.note) };
                if no {
                    x.state = Step::Stuck;
                }
            }
            let lead = t.lead().id.clone();
            let to = if w.from.is_empty() { lead.clone() } else { w.from.clone() };
            t.post("user", &to, "say", 0, &format!("{}: {}{}", if no { "Won’t do" } else { "Done" }, w.text, if w.answer.is_empty() { String::new() } else { format!("\n{}", w.answer) }));
            anyhow::Ok((lead, w.from, said, free, t.state == State::Paused && t.note.starts_with(WAITS)))
        })?;
        Self::moved(d);
        // What Ghost itself asked for needs no answer.
        if !from.is_empty() {
            if from != lead && d.team.lock().unwrap().member(&from).is_some_and(|m| !m.gone && m.task.is_some()) {
                self.tell_member(d, &from, &said, false);
            }
            let list = free.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(", ");
            let next = match (free.is_empty(), no) { (true, _) => String::new(), (_, true) => format!("\n\nThis held up {list}. Find another way with plan, or take it off the board."), _ => format!("\n\n{list} can begin now and is handed out by itself.") };
            self.tell_member(d, &lead, &format!("{said}{next}"), no || free.is_empty());
        }
        if paused {
            return self.go_team(d, "The user has looked at what the team waited for.");
        }
        self.team_step(d);
        Ok(())
    }

    fn plan_board(self: &Arc<Self>, d: &Arc<Desk>, a: &Value) -> anyhow::Result<String> {
        let (said, tell) = self.change(d, |t| {
            let road = t.new_road(&a["stages"])?;
            let mut tasks = t.tasks.clone();
            // New stages after the end: what was made before is finished, like a stage.
            let after = road.is_some() && t.state == State::Done && t.stage().is_none();
            if after {
                tasks.clear();
            }
            let (mut next, mut tell, mut fresh) = (t.next.max(1), vec![], 0);
            for id in numbers(&a["drop"]) {
                let Some(x) = tasks.iter().find(|x| x.id == id) else { continue };
                ensure!(x.state != Step::Done, "#{id} is done and part of the shared version. Plan a new task if it should go again.");
                if let (Step::Working, Some(o)) = (x.state, &x.owner) {
                    tell.push((o.clone(), id, format!("Your task #{id} was taken off the board. Stop working on it and end your message. The next one comes by itself.")));
                }
                tasks.retain(|x| x.id != id);
                tasks.iter_mut().for_each(|x| x.needs.retain(|n| *n != id));
            }
            for v in a["tasks"].as_array().into_iter().flatten() {
                let id = number(&v["id"]).filter(|n| *n > 0).unwrap_or(next);
                let (title, detail) = (words(v, "title"), words(v, "detail"));
                let owner = match words(v, "owner") {
                    n if n.is_empty() => None,
                    n => {
                        let found = Self::find_member(t, &n).ok_or_else(|| anyhow::anyhow!("There is nobody called \"{n}\" in the team. The agents are: {}.", t.agents().map(|m| m.name.clone()).collect::<Vec<_>>().join(", ")))?;
                        ensure!(found != t.lead().id, "#{id} can't be yours. The agents do the tasks.");
                        Some(found)
                    }
                };
                let at = tasks.iter().position(|x| x.id == id);
                let x = match at {
                    Some(i) => &mut tasks[i],
                    None => {
                        ensure!(!title.is_empty() && !detail.is_empty(), "#{id} is new, so it needs a title and a detail.");
                        ensure!(id >= next || t.task(id).is_none() && t.posts.iter().all(|p| p.task != id), "#{id} was used before. The next free number is {next}.");
                        next = next.max(id + 1);
                        fresh += 1;
                        tasks.push(Task { id, ..Default::default() });
                        tasks.last_mut().unwrap()
                    }
                };
                ensure!(at.is_none() || x.state != Step::Done, "#{id} is already done. Plan a new task for what should be different.");
                let was = (x.title.clone(), x.detail.clone());
                if !title.is_empty() {
                    x.title = clip(&title, 120);
                }
                if !detail.is_empty() {
                    x.detail = detail;
                }
                if v["needs"].is_array() {
                    x.needs = numbers(&v["needs"]).into_iter().filter(|n| *n != id).collect();
                    x.needs.sort_unstable();
                    x.needs.dedup();
                }
                if v["owner"].is_string() {
                    x.wanted = owner;
                }
                if let Some(f) = v["first"].as_bool() {
                    x.first = f;
                }
                if x.state == Step::Stuck {
                    x.state = Step::Open;
                    x.note = format!("It was tried before and got stuck: {}\nThe task was changed since then. What was done so far is in your folder.", x.note);
                }
                if let (Step::Working, Some(o), true) = (x.state, &x.owner, at.is_some() && was != (x.title.clone(), x.detail.clone())) {
                    tell.push((o.clone(), 0, format!("The orchestrator changed your task #{id}. This counts from now on:\n\n{}\n\n{}", x.title, x.detail)));
                }
            }
            tasks.sort_by_key(|x| x.id);
            Team::check(&tasks, &if after { t.tasks.iter().chain(&t.past).cloned().collect::<Vec<_>>() } else { t.past.clone() }).map_err(anyhow::Error::msg)?;
            if let Some(mut road) = road {
                if after {
                    if t.stages.is_empty() {
                        road.insert(0, Stage { text: "What the team made before".into(), landed: t.landed.clone(), report: t.last.report.clone(), done: true, tasks: t.tasks.iter().map(|x| x.id).collect(), ms: t.ms, cost: t.cost(), ended: now_ms(), ..Default::default() });
                    }
                    (t.leg_ms, t.leg_cost) = (t.ms, t.cost());
                    t.fold();
                    keep_past(t);
                }
                t.stages = road;
            }
            (t.tasks, t.next) = (tasks, next);
            for (o, id, _) in tell.iter().filter(|x| x.1 > 0) {
                if let Some(m) = t.member_mut(o).filter(|m| m.task == Some(*id)) {
                    m.task = None;
                }
                t.claims.retain(|_, c| c != id);
            }
            if a["rules"].is_string() {
                t.rules = clip(&words(a, "rules"), 12_000);
            }
            if a["final"].is_string() {
                t.last.detail = clip(&words(a, "final"), 1000);
            }
            if !t.all_done() && t.last.state != Step::Open {
                (t.last.state, t.last.since) = (Step::Open, 0);
            }
            // The user went on with a team that had finished.
            if t.state == State::Done && !t.all_done() {
                (t.state, t.landed) = (State::Working, None);
                t.note.clear();
            }
            anyhow::Ok((format!("{}{}", if fresh > 0 { format!("{fresh} new. ") } else { String::new() }, t.board()), tell))
        })?;
        Self::moved(d);
        for (who, id, text) in tell {
            self.tell_member(d, &who, &text, id == 0);
            // Its work isn't wanted any more.
            if id > 0 {
                let _ = self.wind_down(&who, true);
            }
        }
        self.team_step(d);
        Ok(format!("{said}\n\nFree agents begin with what is ready. End your message when nothing else needs you now."))
    }

    async fn look_at(self: &Arc<Self>, d: &Arc<Desk>, a: &Value) -> anyhow::Result<String> {
        let id = number(&a["task"]).ok_or_else(|| anyhow::anyhow!("`task` is missing."))?;
        let paths: Vec<String> = a["paths"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(|p| p.replace('\\', "/"))).collect();
        let (x, name, git) = {
            let t = d.team.lock().unwrap();
            let x = t.task(id).cloned().ok_or_else(|| anyhow::anyhow!("There is no #{id} on the board."))?;
            (x.clone(), x.owner.as_ref().map(|o| t.name_of(o)).unwrap_or_default(), t.git)
        };
        let mut out = format!("#{id} {} ({})\n\n{}", x.title, if name.is_empty() { "nobody had it yet".into() } else { name }, x.detail);
        if !x.report.is_empty() {
            out.push_str(&format!("\n\n## Report\n\n{}", x.report));
        }
        if git {
            if let Some((list, patch)) = self.task_changes(d, &x, &paths).await? {
                out.push_str(&if list.trim().is_empty() { "\n\nNo files were changed.".into() } else { format!("\n\n## Changes\n\n{}\n{}", list.trim_end(), crate::util::clip_middle(&patch, 60_000)) });
            }
        } else {
            let files: Vec<String> = d.team.lock().unwrap().claims.iter().filter(|c| *c.1 == id).map(|c| format!("- {}", c.0)).collect();
            if !files.is_empty() {
                out.push_str(&format!("\n\n## Files it changed\n\n{}\n\nThe team shares one folder, so read them where they are.", files.join("\n")));
            }
        }
        Ok(out)
    }

    /// The changes of a task: what waits for the check, or what went into the shared version.
    async fn task_changes(self: &Arc<Self>, d: &Arc<Desk>, x: &Task, paths: &[String]) -> anyhow::Result<Option<(String, String)>> {
        let (lead, project) = { let t = d.team.lock().unwrap(); (t.lead().id.clone(), t.project.clone()) };
        let root = self.open(&lead)?.peek(|s| s.meta.copy.clone()).map(|c| c.root).filter(|r| Path::new(r).is_dir()).unwrap_or(project);
        let root = Path::new(&root);
        Ok(match (&x.commit, &x.from) {
            (Some(c), _) => Some(git::changes(root, &format!("{c}~1"), c, paths).await?),
            (None, Some(f)) if x.state != Step::Done => Some(git::changes(root, "HEAD", f, paths).await?),
            _ => None,
        })
    }

    /// An agent hands in its work.
    async fn hand_in(self: &Arc<Self>, d: &Arc<Desk>, c: &Ctx, a: &Value) -> anyhow::Result<String> {
        let (who, report) = (c.live.id.clone(), words(a, "report"));
        let (task, git, lead) = { let t = d.team.lock().unwrap(); (t.member(&who).and_then(|m| t.task(m.task?)).cloned(), t.git, t.lead().id.clone()) };
        let task = task.ok_or_else(|| anyhow::anyhow!("You have no task at the moment, so there is nothing to hand in. End your message; the next one comes by itself."))?;
        ensure!(report.len() > 20, "Write a `report`: what is there now, what others need to know to build on it, and how you checked it.");
        let id = task.id;
        // Said once. If it hands in again all the same, it has its reasons.
        let first = self.change(d, |t| t.task_mut(id).is_some_and(|x| std::mem::replace(&mut x.ended, -1) != -1));
        if first {
            let left = self.errors_left(&c.live, &c.project, &c.cancel).await;
            ensure!(left.is_empty(), "Not handed in yet, because files you changed still have errors:\n{left}\nRepair them, or call done again if they belong to a part that isn't yours.");
        }
        let (mut from, mut stat) = (None, git::Stat::default());
        let (mut folder, mut newest) = (c.project.clone(), String::new());
        if git {
            let root = PathBuf::from(c.live.peek(|s| s.meta.copy.clone()).ok_or_else(|| anyhow::anyhow!("Your copy is missing."))?.root);
            let marked = git::still_marked(&root).await;
            ensure!(marked.is_empty(), "These files still hold conflict marks from the merge: {}. Bring both sides together first.", marked.join(", "));
            let (new, size) = git::new_files(&root).await;
            ensure!(!first || new.len() < 300 && size < 30_000_000, "Not handed in yet: {} new files with {} MB would become part of the project, such as {}. Build output and installed packages don't belong there: put them into .gitignore. If they all belong to the work, call done again.", new.len(), size / 1_000_000, new.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
            git::keep_all(&root, &format!("#{id} {}", task.title)).await?;
            // What the others finished meanwhile comes in now, while the agent still knows its own part.
            let shared = PathBuf::from(self.open(&lead)?.peek(|s| s.meta.copy.clone()).ok_or_else(|| anyhow::anyhow!("The shared version is missing."))?.root);
            newest = git::head(&shared).await?;
            let both = git::catch_up(&root, &newest).await?;
            if !both.is_empty() {
                self.change(d, |t| if let Some(x) = t.task_mut(id) { x.ended = 0 });
                bail!("Not handed in yet. Others finished something meanwhile that touches the same lines as you. Their work was merged into your copy, and these files now hold conflict marks:\n{}\nBring both sides together so that nothing is lost, check it again and call done once more.", both.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n"));
            }
            folder = root;
        }
        // In a folder that all share, the unfinished work of the others would fail it. There only the end is checked.
        let passed = git && self.run_check(d, c, &folder, git).await?;
        if git {
            let root = folder;
            let state = git::head(&root).await?;
            git::name_state(&root, &format!("{}/{id}", d.id), &state).await?;
            stat = git::stat(&root, &newest, &state).await;
            from = Some(state);
        }
        let text = self.change(d, |t| {
            t.clock_off(id);
            let name = t.name_of(&who);
            if let Some(x) = t.task_mut(id) {
                (x.state, x.report, x.stat, x.from, x.ended) = (Step::Review, clip(&report, 12_000), stat.clone(), from, now_ms());
                x.note.clear();
            }
            if let Some(m) = t.member_mut(&who) {
                m.task = None;
                m.did.retain(|n| *n != id);
                m.did.push(id);
            }
            t.post(&who, &lead, "done", id, &report);
            let x = t.task(id).cloned().unwrap_or_default();
            format!("#{id} \"{}\" is ready for your check. {name} worked on it for {}.{}{}\n\nReport:\n{}\n\nLook at it with team look, then accept it or send it back.\n\n{}", x.title, minutes(x.ms), if git { format!(" {}.", of_stat(&x.stat)) } else { String::new() }, if passed { " The team's check passed on it." } else { "" }, clip(&report, 6000), t.board())
        });
        Self::moved(d);
        c.live.end_turn();
        self.tell_member(d, &lead, &text, true);
        Ok(format!("#{id} is handed in. The orchestrator checks it. Your next task comes by itself."))
    }

    /// Runs the user's check on finished work, and says whether there was one. What it prints when it fails goes to whoever can repair it.
    async fn run_check(self: &Arc<Self>, d: &Arc<Desk>, c: &Ctx, folder: &Path, git: bool) -> anyhow::Result<bool> {
        let lead = {
            let t = d.team.lock().unwrap();
            if t.check.is_empty() {
                return Ok(false);
            }
            t.lead().id == c.live.id
        };
        let not = if lead { "Not finished" } else { "Not handed in" };
        let at = |text: &str| {
            if let Some(n) = d.now.lock().unwrap().get_mut(&c.live.id) {
                (n.text, n.since) = (text.into(), now_ms());
            }
            self.show_team(d);
        };
        let _one = match d.checks.try_lock() {
            Ok(one) => one,
            Err(_) => {
                at("Waits for another agent's check");
                tokio::select! {
                    one = d.checks.lock() => one,
                    _ = c.cancel.cancelled() => bail!("{not}, because you were stopped before the team's check could run."),
                }
            }
        };
        // It may have been changed while this one waited.
        let command = d.team.lock().unwrap().check.clone();
        if command.is_empty() {
            return Ok(false);
        }
        at("Runs the team's check");
        if !git {
            self.before_change(&c.live).await;
        }
        let (me, session, call) = (self.clone(), c.live.id.clone(), c.call.clone());
        let on = Arc::new(move |s: &str| me.emit(&session, Kind::Output { call: call.clone(), text: crate::shell::strip_ansi(s) }));
        let ran = c.live.shells.run(&command, "The team's check", folder, self.settings().hidden_screen, CHECK, &c.cancel, &Default::default(), on).await?;
        if let Some(p) = ran.left.as_ref().and_then(|(id, _)| c.live.shells.get(id)) {
            p.kill();
            c.live.shells.forget(&p.id);
        }
        if git {
            // Everything was committed before, so this is only what the check itself left.
            git::clear_up(folder).await?;
        }
        ensure!(!ran.stopped, "{not}, because the team's check was stopped before its end.");
        if ran.exit == Some(0) {
            return Ok(true);
        }
        let how = if ran.timed_out { format!("took longer than {}", minutes(CHECK.as_millis() as u64)) } else { format!("ended with exit code {}", ran.exit.unwrap_or(-1)) };
        bail!("{not} yet: the team's check {how}. Ghost ran `{}` in your folder, and this is what it printed:\n\n{}\n\nFind the cause and repair it, then call {} again. {}", clip(&command, 300), crate::shell::for_model(&ran.text, &history::dir(&c.live.id).join("output")), if lead { "finish" } else { "done" }, if lead { "If it belongs to one part, put a task for it on the board." } else { "If it fails because of something outside your task, call team with stuck and say what." })
    }

    async fn stuck(self: &Arc<Self>, d: &Arc<Desk>, l: &Arc<Live>, a: &Value) -> anyhow::Result<String> {
        let text = words(a, "text");
        ensure!(!text.is_empty(), "Say in `text` why you can't go on and what would help.");
        let id = d.team.lock().unwrap().member(&l.id).and_then(|m| m.task).ok_or_else(|| anyhow::anyhow!("You have no task at the moment."))?;
        self.give_up(d, l, id, &text).await;
        l.end_turn();
        Ok(format!("#{id} is back with the orchestrator, with everything you did. Your next task comes by itself."))
    }

    async fn accept(self: &Arc<Self>, d: &Arc<Desk>, a: &Value) -> anyhow::Result<String> {
        let id = number(&a["task"]).ok_or_else(|| anyhow::anyhow!("`task` is missing."))?;
        let _one = d.turn.lock().await;
        let (x, git, lead) = { let t = d.team.lock().unwrap(); (t.task(id).cloned(), t.git, t.lead().id.clone()) };
        let x = x.ok_or_else(|| anyhow::anyhow!("There is no #{id} on the board."))?;
        ensure!(x.state == Step::Review, "#{id} doesn't wait for your check.");
        let mut commit = None;
        if let (true, Some(from)) = (git, &x.from) {
            let root = self.place(d, &lead).await?;
            // Small repairs of its own must not get lost, and must not stand in the way.
            git::keep_all(&root, "Small repairs").await?;
            let said = Some(words(a, "commit")).filter(|m| !m.is_empty()).unwrap_or_else(|| x.title.clone());
            let taken = git::take(&root, from, &said).await.map_err(|e| anyhow::anyhow!("#{id} couldn't be brought in, and the shared version is as it was. Git says: {e}"))?;
            if !taken.conflicts.is_empty() {
                let files = taken.conflicts.join(", ");
                self.change(d, |t| {
                    if let Some(x) = t.task_mut(id) {
                        (x.state, x.ended) = (Step::Open, 0);
                        x.note = format!("This task is finished and that work is already in your folder, so don't do it again. But what came into the shared version meanwhile touches the same lines in {files}. Only bring both together, check it and hand it in again.");
                    }
                    let to = x.owner.clone().unwrap_or_default();
                    t.post(&lead, &to, "back", id, &format!("Meets other work in {files}"));
                });
                Self::moved(d);
                self.team_step(d);
                return Ok(format!("#{id} changes the same lines as work that came in meanwhile: {files}. Nothing was brought in. It's back on the board so that its agent can bring both together. You don't have to do anything."));
            }
            commit = taken.commit;
        }
        let board = self.change(d, |t| {
            if let Some(x) = t.task_mut(id) {
                (x.state, x.commit, x.from, x.first) = (Step::Done, commit, None, false);
            }
            t.claims.retain(|_, c| *c != id);
            let to = x.owner.clone().unwrap_or_default();
            t.post(&lead, &to, "take", id, &x.title);
            t.board()
        });
        Self::moved(d);
        self.team_step(d);
        Ok(format!("#{id} is part of the shared version.\n\n{board}"))
    }

    fn send_back(self: &Arc<Self>, d: &Arc<Desk>, a: &Value) -> anyhow::Result<String> {
        let (id, text) = (number(&a["task"]).ok_or_else(|| anyhow::anyhow!("`task` is missing."))?, words(a, "text"));
        ensure!(!text.is_empty(), "Say in `text` what has to change.");
        let name = self.change(d, |t| {
            let x = t.task_mut(id).ok_or_else(|| anyhow::anyhow!("There is no #{id} on the board."))?;
            ensure!(matches!(x.state, Step::Review | Step::Stuck), "#{id} can't be sent back, because nobody handed it in. To change a task, use plan.");
            (x.state, x.ended) = (Step::Open, 0);
            x.note = format!("This task was worked on before, and that work is in your folder. The orchestrator checked it and sent it back:\n{text}{}", if x.report.is_empty() { String::new() } else { format!("\n\nThe report it was handed in with:\n{}", clip(&x.report, 3000)) });
            let to = x.owner.clone().unwrap_or_default();
            let lead = t.lead().id.clone();
            t.post(&lead, &to, "back", id, &text);
            anyhow::Ok(t.name_of(&to))
        })?;
        Self::moved(d);
        self.team_step(d);
        Ok(format!("#{id} is back on the board. {name} gets it again, or whoever is free first."))
    }

    // ---- the end

    async fn finish_team(self: &Arc<Self>, d: &Arc<Desk>, c: &Ctx, a: &Value) -> anyhow::Result<String> {
        let (l, report) = (&c.live, words(a, "report"));
        ensure!(report.len() > 20, "Write a `report` for the user: what they have now, how you checked it and what they should know.");
        let all_done = || {
            let t = d.team.lock().unwrap();
            let open: Vec<String> = t.tasks.iter().filter(|x| x.state != Step::Done).map(|x| format!("#{}", x.id)).collect();
            ensure!(open.is_empty(), "These tasks aren't done: {}. Finish them first, or take them off the board if the goal doesn't need them.", open.join(", "));
            Ok((t.git, !t.check.is_empty()))
        };
        let (git, check) = all_done()?;
        let folder = if git {
            let _one = d.turn.lock().await;
            let root = self.place(d, &l.id).await?;
            let marked = git::still_marked(&root).await;
            ensure!(marked.is_empty(), "These files still hold conflict marks from the merge: {}. Bring both sides together first.", marked.join(", "));
            if check {
                git::keep_all(&root, "Finishing touches").await?;
            }
            root
        } else {
            c.project.clone()
        };
        if check {
            self.run_check(d, c, &folder, git).await?;
            // That may have taken a while.
            all_done()?;
        }
        self.change(d, |t| t.last.report = clip(&report, 12_000));
        let said = self.bring_home(d).await?;
        if d.team.lock().unwrap().state != State::Working {
            l.forget_mail();
        }
        Ok(said)
    }

    /// Brings the shared version into the user's branch, or asks them when something stands in the way. With more stages to come,
    /// nobody waits for an answer: what both changed is brought together by the orchestrator, and the rest comes with the next stage.
    async fn bring_home(self: &Arc<Self>, d: &Arc<Desk>) -> anyhow::Result<String> {
        let _one = d.turn.lock().await;
        let (git, lead, project, more) = { let t = d.team.lock().unwrap(); (t.git, t.lead().id.clone(), t.project.clone(), t.goes_on()) };
        let (mut landed, mut late) = (None, None);
        if git {
            self.place(d, &lead).await?;
            let copy = self.open(&lead)?.peek(|s| s.meta.copy.clone()).ok_or_else(|| anyhow::anyhow!("The shared version is missing."))?;
            let (root, of) = (Path::new(&copy.root), Path::new(&project));
            git::keep_all(root, "Finishing touches").await?;
            let before = git::head(of).await?;
            let keep = ("keep".to_string(), "Leave it on its own branch".to_string());
            let tried = match self.free(&lead, &project) {
                Ok(()) => git::copy_merge(&copy).await,
                Err(e) => Err(e),
            };
            let ask = match tried {
                Ok(m) if m.conflicts.is_empty() => {
                    landed = Some(Landed { commits: git::between(of, &before, "HEAD").await, stat: git::stat(of, &before, "HEAD").await, into: m.into, before });
                    None
                }
                Ok(m) if more => {
                    let both = git::catch_up(root, &git::head(of).await?).await?;
                    bail!("Not saved yet: while the team worked, the user changed {} in {} too. Their newest version was merged into your folder.{} Solve this yourself, so that nothing of either side is lost. Then check it again and call team with finish.", list(&m.conflicts), m.into, if both.is_empty() { String::new() } else { format!(" These files hold conflict marks:\n{}\n", both.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")) });
                }
                Err(e) if more => {
                    late = Some(e.to_string());
                    None
                }
                Ok(m) => Some(Question {
                    title: "You changed the same lines".into(),
                    text: format!("While the team worked, {} changed in {} too. The team can bring both together, so that nothing of yours or theirs is lost.", list(&m.conflicts), m.into),
                    options: vec![("join".into(), "Let the team bring them together".into()), keep],
                }),
                Err(e) => Some(Question { title: "The result can’t come into your project yet".into(), text: e.to_string(), options: vec![("again".into(), "Try again".into()), keep] }),
            };
            if let Some(q) = ask {
                let (title, text) = (q.title.clone(), q.text.clone());
                self.change(d, |t| (t.state, t.ask) = (State::Asking, Some(q)));
                self.emit(&lead, Kind::Told { title, text: text.clone() });
                return Ok(format!("The work is finished, but it couldn't be brought into the user's project yet: {text}\nThe app has asked the user how to go on. End your message with a short summary of what the team made."));
            }
        }
        let said = if more {
            let came = landed.is_some();
            let said = self.stage_over(d, landed, late);
            if came {
                // The next stage begins from what is in the project now, together with what the user did there. What only served the old tasks can go.
                let root = self.place(d, &lead).await?;
                git::catch_up(&root, &git::head(Path::new(&project)).await?).await?;
                git::drop_states(Path::new(&project), &d.id).await;
            }
            said
        } else {
            self.over(d, landed)
        };
        if let Ok(l) = self.open(&lead) {
            self.keep_up(&l);
        }
        Ok(said)
    }

    /// A stage is finished, and the next one begins without a pause.
    fn stage_over(self: &Arc<Self>, d: &Arc<Desk>, landed: Option<Landed>, late: Option<String>) -> String {
        let (lead, name, title, said, next, look) = self.change(d, |t| {
            let (i, all) = (t.stage().unwrap_or(0), t.stages.len());
            let said = match (&landed, &late) {
                (Some(l), _) if l.commits > 0 => format!("{} commit{} in {}. {}.", l.commits, if l.commits == 1 { "" } else { "s" }, l.into, of_stat(&l.stat)),
                (_, Some(_)) => "It couldn't come into the user's project yet, so it comes with the next stage. They know why.".into(),
                _ => "The result is in the project.".to_string(),
            };
            if let Some(why) = &late {
                t.want("", &format!("Stage {} is finished, but it couldn’t come into your project yet. {why} It comes with the end of the next stage.", i + 1));
            } else {
                t.unblocked();
            }
            t.end_stage(landed);
            t.fold();
            keep_past(t);
            t.last = Task { title: t.last.title.clone(), detail: std::mem::take(&mut t.last.detail), ..Default::default() };
            let (lead, text) = (t.lead().id.clone(), t.stages[i].text.clone());
            t.post(&lead, "user", "stage", 0, &format!("{text}\n\n{said}"));
            (lead, t.name.clone(), format!("Stage {} of {all} is done", i + 1), format!("{text}. {said}"), t.road(), t.look || t.stages[i].look)
        });
        Self::moved(d);
        if look {
            self.pause_team(d, &format!("{title}: {} Have a look, write to the orchestrator what should be different, and press Go on.", said.trim_end()));
            return format!("{title}. {said} Its tasks have left the board.\n\n{next}\n\nThe user looks at this stage before the next one begins. So end your message now with what they can try or look at. You're woken when they go on.");
        }
        self.emit(&lead, Kind::Told { title: format!("{name}: {}", title.to_lowercase()), text: said.clone() });
        format!("{title}. {said} Its tasks have left the board.\n\n{next}\n\nGo on right away: look at what the next stage needs, change the stages if you learned something, and put its tasks on the board with plan.")
    }

    fn over(self: &Arc<Self>, d: &Arc<Desk>, landed: Option<Landed>) -> String {
        let (lead, name, said) = self.change(d, |t| {
            let said = match &landed {
                Some(l) if l.commits > 0 => format!("{} commit{} in {}. {}.", l.commits, if l.commits == 1 { "" } else { "s" }, l.into, of_stat(&l.stat)),
                _ => "The result is in the project folder.".into(),
            };
            t.end_stage(landed.clone());
            if landed.is_some() {
                t.unblocked();
            }
            (t.state, t.ask, t.landed) = (State::Done, None, landed);
            t.note.clear();
            if t.last.since > 0 {
                t.last.ms += (now_ms() - t.last.since).max(0) as u64;
            }
            (t.last.state, t.last.since, t.last.ended) = (Step::Done, 0, now_ms());
            let lead = t.lead().id.clone();
            t.post(&lead, "user", "end", 0, &said);
            (lead, t.name.clone(), said)
        });
        self.emit(&lead, Kind::Told { title: format!("The team “{name}” is done"), text: said.clone() });
        format!("The team's work is finished. {said} End your message with a short summary for the user. If they want something else later, plan new tasks, or new stages for something long, and finish again.")
    }

    async fn answer_team(self: &Arc<Self>, d: &Arc<Desk>, choice: &str) -> anyhow::Result<()> {
        ensure!(d.team.lock().unwrap().state == State::Asking, "There is nothing to decide any more.");
        let lead = d.team.lock().unwrap().lead().id.clone();
        match choice {
            "again" => {
                self.change(d, |t| (t.state, t.ask) = (State::Working, None));
                self.bring_home(d).await?;
                if d.team.lock().unwrap().state == State::Done {
                    self.tidy(d).await;
                }
            }
            "join" => {
                let both = {
                    let _one = d.turn.lock().await;
                    let root = self.place(d, &lead).await?;
                    let project = d.team.lock().unwrap().project.clone();
                    git::catch_up(&root, &git::head(Path::new(&project)).await?).await?
                };
                self.change(d, |t| {
                    (t.state, t.ask) = (State::Working, None);
                    (t.last.state, t.last.since) = (Step::Working, now_ms());
                });
                Self::moved(d);
                self.tell_member(d, &lead, &format!("While the team worked, the user changed the project too, and wants both brought together. Their newest version was merged into your folder.{} Solve this yourself, so that nothing of either side is lost. Then check the whole again and call team with finish.", if both.is_empty() { String::new() } else { format!(" These files hold conflict marks:\n{}\n", both.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n")) }), true);
            }
            "keep" => {
                let branch = self.open(&lead)?.peek(|s| s.meta.copy.as_ref().map(|c| c.branch.clone())).unwrap_or_default();
                self.over(d, None);
                self.change(d, |t| t.note = format!("The result is on the branch {branch}. Your own branch is as you left it."));
                self.tidy(d).await;
            }
            _ => bail!("There is no such choice."),
        }
        Ok(())
    }

    // ---- without Git: who may change which file

    /// Files belong to the task that changed them first. An error says who has it.
    pub(crate) fn team_claims(&self, l: &Live, path: &Path) -> Result<(), String> {
        let Some((d, seat)) = self.desk_of(l) else { return Ok(()) };
        let (has, name, mine) = {
            let t = d.team.lock().unwrap();
            if t.git || seat.lead {
                return Ok(());
            }
            let key = show(path, Path::new(&t.project)).to_lowercase();
            let mine = t.member(&l.id).and_then(|m| m.task);
            let other = t.claims.get(&key).filter(|c| Some(**c) != mine).copied();
            (other, other.and_then(|c| t.task(c)?.owner.clone()).map(|o| t.name_of(&o)).unwrap_or_default(), mine.map(|m| (key, m)))
        };
        if let Some(c) = has {
            return Err(format!("This file belongs to #{c} of {name} until that task is accepted. Do something else first, or agree with {name} through team tell."));
        }
        if let Some((key, id)) = mine {
            if !d.team.lock().unwrap().claims.contains_key(&key) {
                self.change(&d, |t| t.claims.insert(key, id));
            }
        }
        Ok(())
    }

    // ---- what the window asks for

    /// Everything the window can do with teams goes through here: `op` says what.
    pub async fn team_call(self: &Arc<Self>, a: &Value) -> anyhow::Result<Value> {
        let op = a["op"].as_str().unwrap_or("");
        if op == "list" {
            let mut all: Vec<Value> = self.teams.lock().unwrap().values().map(|d| {
                let t = d.team.lock().unwrap();
                json!({"id": t.id, "name": t.name, "project": t.project, "state": t.state, "done": t.done(), "tasks": t.tasks.len(), "stage": t.stage().unwrap_or(t.stages.len()), "stages": t.stages.len(), "wants": t.open_wants().count(), "agents": t.agents().count(), "updated": t.updated, "created": t.created, "note": t.note})
            }).collect();
            all.sort_by_key(|t| std::cmp::Reverse(t["created"].as_i64()));
            return Ok(json!(all));
        }
        if op == "new" {
            return Ok(json!(self.new_team(serde_json::from_value(a["team"].clone())?).await?));
        }
        // Where a team could work, before it's made.
        if op == "place" {
            let p = PathBuf::from(words(a, "project"));
            ensure!(p.is_dir(), "{} isn’t a folder.", p.display());
            let git = git::has_commit(&p).await;
            let loose = if git { git::status(&p).await.ok().flatten().map_or(0, |r| r.files.len()) } else { 0 };
            return Ok(json!({"project": p, "git": git, "loose": loose, "check": crate::suggest::check(&p)}));
        }
        let d = self.desk(a["id"].as_str().unwrap_or(""))?;
        let member = || -> anyhow::Result<String> {
            let id = words(a, "member");
            ensure!(d.team.lock().unwrap().member(&id).is_some_and(|m| !m.gone), "This agent is no longer in the team.");
            Ok(id)
        };
        match op {
            "get" => return Ok(self.team_view(&d)),
            "task" => {
                let id = number(&a["task"]).unwrap_or(0);
                let (x, git) = { let t = d.team.lock().unwrap(); (if id == 0 { Some(t.last.clone()) } else { t.task(id).cloned() }, t.git) };
                let x = x.ok_or_else(|| anyhow::anyhow!("This task is no longer on the board."))?;
                let (list, patch) = if git { self.task_changes(&d, &x, &[]).await.ok().flatten().unwrap_or_default() } else { Default::default() };
                let files: Vec<String> = d.team.lock().unwrap().claims.iter().filter(|c| *c.1 == id).map(|c| c.0.clone()).collect();
                return Ok(json!({"task": x, "list": list, "patch": clip(&patch, 400_000), "claims": files}));
            }
            // A stage with the tasks it had.
            "stage" => {
                let t = d.team.lock().unwrap();
                let s = number(&a["stage"]).and_then(|n| t.stages.get(n as usize)).ok_or_else(|| anyhow::anyhow!("This stage is no longer there."))?;
                let tasks: Vec<Value> = s.tasks.iter().filter_map(|n| t.task(*n)).map(|x| json!({"id": x.id, "title": x.title, "owner": x.owner.as_ref().map(|o| t.name_of(o)).unwrap_or_default(), "stat": x.stat, "ms": x.ms})).collect();
                return Ok(json!({"stage": s, "tasks": tasks}));
            }
            "undo" => self.undo_change(&d, number(&a["change"]).unwrap_or(0)).await?,
            "seen" => self.change(&d, |t| t.seen = t.changes.last().map_or(0, |c| c.n)),
            "settle" => self.settle(&d, number(&a["want"]).unwrap_or(0), &words(a, "text"), a["no"] == true)?,
            "pause" => self.pause_team(&d, PAUSED),
            "go" => {
                let closed = d.team.lock().unwrap().note == CLOSED;
                self.go_team(&d, if closed { "Ghost was closed in the middle of the work and runs again. A step that ran at that moment may not have happened, so check where things stand. Background commands, programs and pages you had open have ended." } else { "The team was paused and goes on now." })?
            }
            "stop" => {
                self.change(&d, |t| if t.state == State::Working { (t.state, t.note) = (State::Paused, PAUSED.into()) });
                let ids: Vec<String> = d.team.lock().unwrap().members.iter().map(|m| m.id.clone()).collect();
                ids.iter().for_each(|id| self.stop(id));
            }
            "answer" => self.answer_team(&d, &words(a, "choice")).await?,
            "set" => self.set_team(&d, a)?,
            "set_task" => self.set_task(&d, a)?,
            "add" => {
                let new: Vec<New> = serde_json::from_value(a["agents"].clone())?;
                ensure!(!new.is_empty(), "Say who should join.");
                ensure!(d.team.lock().unwrap().agents().count() + new.len() <= MOST, "A team can have up to {MOST} agents.");
                let mut names = vec![];
                for n in &new {
                    let id = self.seat(&d, n, false)?;
                    names.push(self.change(&d, |t| {
                        let name = t.name_of(&id);
                        t.post("user", &id, "join", 0, &format!("{name} joined the team."));
                        format!("{name}{}", if n.about.trim().is_empty() { String::new() } else { format!(" ({})", clip(n.about.trim(), 200)) })
                    }));
                }
                Self::moved(&d);
                let (lead, free, board) = { let t = d.team.lock().unwrap(); (t.lead().id.clone(), t.tasks.iter().filter(|x| t.ready(x)).count(), t.board()) };
                // With enough ready tasks there is nothing to decide: they're simply handed out.
                let text = format!("The user added {} to the team. {}\n\n{board}", names.join(", "), if free >= new.len() { "There are enough ready tasks for now." } else { "There isn't enough to do for everybody at the moment. If the work can be cut so that more runs at the same time, change the plan. If it can't, leave it as it is." });
                let done = d.team.lock().unwrap().state == State::Done;
                self.tell_member(&d, &lead, &text, free < new.len() && !done);
                self.team_step(&d);
            }
            "remove" => {
                let who = member()?;
                ensure!(d.team.lock().unwrap().lead().id != who, "The orchestrator can’t leave its team.");
                self.let_go(&d, &who, a["now"] == true).await?;
            }
            "keep" => {
                let who = member()?;
                self.change(&d, |t| if let Some(m) = t.member_mut(&who) { m.leaving = false });
                self.wind_down(&who, false)?;
            }
            "set_member" => self.set_member(&d, &member()?, a, "The user")?,
            "resume" => {
                let who = member()?;
                let task = self.change(&d, |t| t.member_mut(&who).and_then(|m| { m.held = false; m.task }));
                self.tell_member(&d, &who, &task.map_or("The user wants you to go on.".into(), |id| format!("The user had stopped you and wants you to go on now with your task #{id}.")), true);
                self.team_step(&d);
            }
            "delete" => self.delete_team(&d).await?,
            _ => bail!("Unknown request about a team: {op}"),
        }
        Ok(Value::Null)
    }

    fn set_team(self: &Arc<Self>, d: &Arc<Desk>, a: &Value) -> anyhow::Result<()> {
        let goal = a["goal"].as_str().map(str::trim).filter(|g| !g.is_empty());
        let (lead, news, agents) = self.change(d, |t| {
            let (mut news, mut agents) = (vec![], vec![]);
            if let Some(n) = a["name"].as_str().map(str::trim).filter(|n| !n.is_empty()) {
                t.name = clip(n, 60);
            }
            if let Some(g) = goal.filter(|g| *g != t.goal) {
                t.goal = g.into();
                // These are the user's own words again.
                t.first_goal.clear();
                if t.state == State::Done {
                    (t.state, t.landed, t.last.state) = (State::Working, None, Step::Open);
                }
                let to = t.lead().id.clone();
                t.post("user", &to, "goal", 0, g);
                news.push(format!("The user changed the goal. This counts from now on:\n\n{g}\n\nLook at which stages and tasks still fit, and change them where they don't."));
            }
            if let Some(r) = a["rules"].as_str().map(str::trim).filter(|r| *r != t.rules) {
                t.rules = clip(r, 12_000);
                news.push(format!("The user changed the team's rules to:\n\n{}", if t.rules.is_empty() { "(none)" } else { &t.rules }));
                agents.extend(news.last().cloned());
            }
            if let Some(c) = a["check"].as_str().map(str::trim).filter(|c| *c != t.check) {
                t.check = c.into();
                let how = |lead| if t.check.is_empty() { "The user took the team's check away. Tasks count as finished without it.".into() } else { format!("The user changed the team's check. This counts from now on.{}", t.about_check(lead)) };
                news.push(how(true));
                agents.push(how(false));
            }
            if let Some(l) = a["look"].as_bool() {
                t.look = l;
            }
            if a["few"].is_number() || a["many"].is_number() {
                let old = t.range();
                let (few, many) = (number(&a["few"]).unwrap_or(old.0 as u32), number(&a["many"]).unwrap_or(old.1 as u32));
                let most = MOST as u32;
                // The one that was changed moves the other along.
                (t.few, t.many) = if a["many"].is_number() { (few.clamp(1, many.clamp(1, most)), many.clamp(1, most)) } else { (few.clamp(1, most), many.clamp(few.clamp(1, most), most)) };
                if t.range() != old {
                    news.push(format!("The user now allows you {} to {} agents. Change their number only if the work gains from it.", t.few, t.many));
                }
            }
            if let Some(l) = a["limit"].as_f64() {
                t.limit = l.max(0.0);
            }
            if let Some(m) = a["mode"].as_str().and_then(|_| serde_json::from_value(a["mode"].clone()).ok()) {
                t.mode = m;
            }
            (t.lead().id.clone(), news, agents)
        });
        if a["mode"].is_string() {
            let (ids, mode): (Vec<String>, Mode) = { let t = d.team.lock().unwrap(); (t.members.iter().filter(|m| !m.gone).map(|m| m.id.clone()).collect(), t.mode) };
            ids.iter().filter_map(|id| self.open(id).ok()).for_each(|l| self.set_mode(&l, mode));
        }
        if !news.is_empty() {
            Self::moved(d);
            // Rules and the check also reach those who already work.
            if !agents.is_empty() {
                self.tell_busy(d, &agents.join("\n\n"));
            }
            self.tell_member(d, &lead, &news.join("\n\n"), goal.is_some());
        }
        Ok(())
    }

    /// Lets an agent go. It brings what it's doing to a safe point first. Asked a second time, it stops at once.
    async fn let_go(self: &Arc<Self>, d: &Arc<Desk>, who: &str, now: bool) -> anyhow::Result<()> {
        let l = self.open(who)?;
        self.change(d, |t| if let Some(m) = t.member_mut(who) { m.leaving = true });
        if !l.is_running() {
            self.leave(d, who).await;
        } else if now {
            self.stop(who);
        } else {
            self.wind_down(who, true)?;
        }
        Ok(())
    }

    /// Tells those who work about something that counts for everybody.
    fn tell_busy(self: &Arc<Self>, d: &Arc<Desk>, text: &str) {
        let busy: Vec<String> = d.team.lock().unwrap().agents().filter(|m| m.task.is_some()).map(|m| m.id.clone()).collect();
        busy.iter().for_each(|id| self.tell_member(d, id, text, false));
    }

    /// Finds the model somebody means. The list is what the user has connected.
    fn model_named(&self, name: &str) -> anyhow::Result<crate::models::Model> {
        let all = self.known_models();
        let full = self.settings().full(name);
        all.iter().find(|m| m.id == name || m.id == full).or_else(|| all.iter().find(|m| m.name.eq_ignore_ascii_case(name) || m.id.split(':').nth(1).is_some_and(|x| x.eq_ignore_ascii_case(name)))).cloned().ok_or_else(|| anyhow::anyhow!("There is no model \"{name}\". These can be used:\n{}", self.models_in_words()))
    }
    fn models_in_words(&self) -> String {
        let mut all = self.known_models();
        all.sort_by_key(|m| !m.featured);
        let more = all.len().saturating_sub(40);
        let mut out: Vec<String> = all.iter().take(40).map(|m| format!("- {} ({}{}{})", m.id, m.name, if m.priced { format!(", ${} in and ${} out for a million tokens", m.price_in, m.price_out) } else { String::new() }, if m.efforts.is_empty() { String::new() } else { format!(", effort {}", m.efforts.join(", ")) })).collect();
        if more > 0 {
            out.push(format!("and {more} more"));
        }
        out.join("\n")
    }
    /// The team as the orchestrator may change it.
    fn setup(&self, t: &Team) -> String {
        let (few, many) = t.range();
        let of = |id: &str| self.open(id).map(|l| l.peek(|s| (s.meta.model.clone(), s.meta.effort.clone()))).unwrap_or_default();
        let who: Vec<String> = t.agents().map(|m| { let (model, effort) = of(&m.id); format!("- {}: {model}, effort {effort}, cost ${} so far{}{}", m.name, money(m.cost), if m.about.trim().is_empty() { String::new() } else { format!(". {}", clip(m.about.trim(), 300)) }, if m.leaving { ". Leaves now" } else { "" }) }).collect();
        format!("The goal:\n{}\n\nThe check: {}\n\nAgents (the user allows {few} to {many}):\n{}\n\nThe team has cost ${}{}.\n\nModels:\n{}", t.whole_goal(), if t.check.is_empty() { "none" } else { &t.check }, who.join("\n"), money(t.cost()), if t.limit > 0.0 { format!(" of the user's limit of ${}", money(t.limit)) } else { String::new() }, self.models_in_words())
    }

    /// The orchestrator changes the team itself. All of it is checked before anything happens.
    async fn reshape(self: &Arc<Self>, d: &Arc<Desk>, c: &Ctx, a: &Value) -> anyhow::Result<String> {
        let why = clip(&words(a, "why"), 500);
        let some = |k: &str| a[k].as_str().map(|x| x.trim().to_string());
        let (goal, check) = (some("goal").filter(|g| !g.is_empty()), some("check"));
        let list: Vec<New> = a["members"].as_array().into_iter().flatten().map(|m| serde_json::from_value(m.clone())).collect::<Result<_, _>>().map_err(|e| anyhow::anyhow!("`members` isn't right: {e}"))?;
        let gone: Vec<String> = a["remove"].as_array().into_iter().flatten().filter_map(|n| n.as_str().map(String::from)).collect();
        if goal.is_none() && check.is_none() && list.is_empty() && gone.is_empty() {
            return Ok(self.setup(&d.team.lock().unwrap().clone()));
        }
        ensure!(!why.is_empty(), "Say `why` in one sentence. The user reads it next to the change.");
        // Which agents change, which are new and which go.
        let sort = || -> anyhow::Result<(Vec<(String, New)>, Vec<New>, Vec<String>)> {
            let t = d.team.lock().unwrap();
            let lead = t.lead().id.clone();
            let (mut old, mut new, mut out) = (vec![], vec![], vec![]);
            for n in &gone {
                let id = Self::find_member(&t, n).ok_or_else(|| anyhow::anyhow!("There is nobody called \"{n}\" in the team."))?;
                ensure!(id != lead, "You lead the team, so you can't leave it.");
                if t.member(&id).is_some_and(|m| !m.leaving) && !out.contains(&id) {
                    out.push(id);
                }
            }
            for n in &list {
                match Self::find_member(&t, &n.name).filter(|_| !n.name.trim().is_empty()) {
                    Some(id) => {
                        ensure!(id != lead, "Your own model and how you lead is up to the user.");
                        ensure!(!out.contains(&id), "{} can't change and leave at once.", n.name);
                        old.push((id, n.clone()));
                    }
                    None => new.push(n.clone()),
                }
            }
            let here = t.agents().filter(|m| !m.leaving).count();
            if !new.is_empty() || !out.is_empty() {
                t.may_have(here + new.len() - out.len()).map_err(anyhow::Error::msg)?;
                ensure!(t.agents().count() + new.len() <= MOST, "A team can have up to {MOST} agents, and those who leave are still here.");
            }
            Ok((old, new, out))
        };
        let (mut old, mut new, _) = sort()?;
        // Names of models and levels, as the service writes them.
        let right = |n: &mut New, now: &str| -> anyhow::Result<()> {
            if !n.model.trim().is_empty() && n.model != now {
                n.model = self.model_named(n.model.trim())?.id;
            }
            if !n.effort.trim().is_empty() {
                let m = self.model(if n.model.is_empty() { now } else { &n.model });
                n.effort = n.effort.trim().to_lowercase();
                ensure!(m.efforts.is_empty() || m.efforts.contains(&n.effort), "{} doesn't have the effort \"{}\". It has: {}.", m.name, n.effort, m.efforts.join(", "));
            }
            Ok(())
        };
        let of = |id: &str| self.open(id).map(|l| l.peek(|s| (s.meta.model.clone(), s.meta.effort.clone()))).unwrap_or_default();
        for (id, n) in &mut old {
            right(n, &of(id).0)?;
        }
        let like = d.team.lock().unwrap().agents().next().map(|m| m.id.clone()).map(|id| of(&id).0).unwrap_or_default();
        for n in &mut new {
            right(n, &like)?;
        }
        let check = match check {
            Some(x) if x == d.team.lock().unwrap().check => None,
            Some(x) => {
                ensure!(!x.is_empty(), "Only the user can take the check away. If it's wrong, set a better one.");
                // Ghost runs it by itself from now on, so it needs the same permission as any other command.
                let folder = c.project.clone();
                crate::tools::permit_command(c, &x, "Use this as the team's check", &folder).await.map_err(|o| anyhow::anyhow!(o.text))?;
                Some(x)
            }
            None => None,
        };
        // The user may have answered a question for that, and changed something meanwhile.
        let (_, _, out) = sort()?;
        let mut said = vec![];
        let mut note = |t: &mut Team, c: Change| {
            said.push(c.said());
            t.changed(Change { why: why.clone(), ..c });
        };
        self.change(d, |t| {
            if let Some(g) = goal.filter(|g| *g != t.goal) {
                if t.first_goal.is_empty() {
                    t.first_goal = t.goal.clone();
                }
                let before = std::mem::replace(&mut t.goal, g.clone());
                note(t, Change { what: "goal".into(), before, after: g, ..Default::default() });
            }
        });
        if let Some(x) = check {
            let text = self.change(d, |t| {
                let before = std::mem::replace(&mut t.check, x.clone());
                note(t, Change { what: "check".into(), before, after: x, ..Default::default() });
                format!("The orchestrator changed the team's check. This counts from now on.{}", t.about_check(false))
            });
            self.tell_busy(d, &text);
        }
        for (id, n) in old {
            let (name, about) = { let t = d.team.lock().unwrap(); (t.name_of(&id), t.member(&id).map(|m| m.about.clone()).unwrap_or_default()) };
            let (model, effort) = of(&id);
            let mut set = json!({});
            for (what, before, after) in [("about", about, clip(n.about.trim(), 4000)), ("model", model, n.model), ("effort", effort, n.effort)] {
                if after.is_empty() || after == before {
                    continue;
                }
                set[what] = json!(after);
                self.change(d, |t| note(t, Change { what: what.into(), who: id.clone(), name: name.clone(), before, after, ..Default::default() }));
            }
            self.set_member(d, &id, &set, "The orchestrator")?;
        }
        for n in new {
            let id = self.seat(d, &n, false)?;
            self.change(d, |t| { let name = t.name_of(&id); note(t, Change { what: "add".into(), who: id.clone(), name, after: n.about.trim().into(), ..Default::default() }) });
        }
        for id in &out {
            let (model, effort) = of(id);
            self.change(d, |t| {
                let (name, about) = t.member(id).map(|m| (m.name.clone(), m.about.clone())).unwrap_or_default();
                let was = Some(New { name: name.clone(), model, effort, about });
                note(t, Change { what: "remove".into(), who: id.clone(), name, was, ..Default::default() })
            });
            self.let_go(d, id, false).await?;
        }
        if said.is_empty() {
            return Ok("That's how it is already, so nothing changed.".into());
        }
        Self::moved(d);
        self.team_step(d);
        let t = d.team.lock().unwrap();
        Ok(format!("{}\n\nThe user can see this and undo it. In the team now:\n{}", said.join("\n"), t.roster()))
    }

    /// The user takes back something that the orchestrator changed.
    async fn undo_change(self: &Arc<Self>, d: &Arc<Desk>, n: u32) -> anyhow::Result<()> {
        let c = d.team.lock().unwrap().changes.iter().find(|c| c.n == n && !c.undone).cloned().ok_or_else(|| anyhow::anyhow!("This is undone already."))?;
        let here = d.team.lock().unwrap().member(&c.who).filter(|m| !m.gone).cloned();
        let gone = || anyhow::anyhow!("{} is no longer in the team.", c.name);
        const SINCE: &str = "This was changed again since then. Undo the newer change first, or set it yourself.";
        match c.what.as_str() {
            "goal" => self.change(d, |t| {
                ensure!(t.goal == c.after, SINCE);
                t.goal = c.before.clone();
                if t.goal == t.first_goal {
                    t.first_goal.clear();
                }
                Ok(())
            })?,
            "check" => {
                let text = self.change(d, |t| {
                    ensure!(t.check == c.after, SINCE);
                    t.check = c.before.clone();
                    Ok(if t.check.is_empty() { "The user took the team's check away. Tasks count as finished without it.".into() } else { format!("The user changed the team's check. This counts from now on.{}", t.about_check(false)) })
                })?;
                self.tell_busy(d, &text);
            }
            "add" => {
                let m = here.ok_or_else(gone)?;
                ensure!(d.team.lock().unwrap().agents().filter(|m| !m.leaving).count() > 1, "A team needs at least one agent.");
                if !m.leaving {
                    self.let_go(d, &m.id, false).await?;
                }
            }
            "remove" => match here {
                Some(m) => {
                    self.change(d, |t| if let Some(m) = t.member_mut(&m.id) { m.leaving = false });
                    self.wind_down(&m.id, false)?;
                }
                None => {
                    ensure!(d.team.lock().unwrap().agents().count() < MOST, "A team can have up to {MOST} agents.");
                    self.seat(d, &c.was.clone().unwrap_or_default(), false)?;
                }
            },
            what => {
                let m = here.ok_or_else(gone)?;
                let now = if what == "about" { m.about } else { self.open(&m.id)?.peek(|s| if what == "model" { s.meta.model.clone() } else { s.meta.effort.clone() }) };
                ensure!(now == c.after, SINCE);
                self.set_member(d, &m.id, &json!({what: c.before}), "The user")?;
            }
        }
        let (lead, text) = self.change(d, |t| {
            if let Some(x) = t.changes.iter_mut().find(|x| x.n == n) {
                x.undone = true;
            }
            let lead = t.lead().id.clone();
            t.post("user", &lead, "say", 0, &format!("Undone: {}", c.said()));
            let goal = if c.what == "goal" { format!("\n\nThe goal is now:\n\n{}\n\nLook at which stages and tasks still fit.", t.whole_goal()) } else { String::new() };
            (lead, format!("The user undid something you had changed: {} Leave it as they want it, and don't do the same again unless they ask for it.{goal}", c.said()))
        });
        Self::moved(d);
        self.tell_member(d, &lead, &text, c.what == "goal");
        self.team_step(d);
        Ok(())
    }

    /// The user changes the board themselves.
    fn set_task(self: &Arc<Self>, d: &Arc<Desk>, a: &Value) -> anyhow::Result<()> {
        let id = number(&a["task"]).filter(|n| *n > 0);
        let (lead, owner, text, wake) = self.change(d, |t| {
            let lead = t.lead().id.clone();
            if a["drop"] == true {
                let id = id.ok_or_else(|| anyhow::anyhow!("Which task?"))?;
                let x = t.task(id).cloned().ok_or_else(|| anyhow::anyhow!("This task is no longer on the board."))?;
                ensure!(x.state != Step::Done, "This task is already done.");
                t.tasks.retain(|x| x.id != id);
                t.tasks.iter_mut().for_each(|x| x.needs.retain(|n| *n != id));
                t.claims.retain(|_, c| *c != id);
                t.post("user", &lead, "say", id, &format!("Took #{id} off the board: {}", x.title));
                let owner = x.owner.filter(|_| x.state == Step::Working);
                if let Some(m) = owner.as_ref().and_then(|o| t.member_mut(o)) {
                    m.task = None;
                }
                return Ok((lead, owner.map(|o| (o, true)), format!("The user took #{id} \"{}\" off the board. Nobody works on it any more. If other tasks need what it would have made, change the plan.", x.title), true));
            }
            let mut tasks = t.tasks.clone();
            let (new, n) = (id.is_none(), id.unwrap_or(t.next));
            if new {
                ensure!(!words(a, "title").is_empty(), "Give the task a title.");
                tasks.push(Task { id: n, ..Default::default() });
            }
            let wanted = match a["owner"].as_str() {
                Some(o) if !o.is_empty() => Some(Some(t.agents().find(|m| m.id == o).map(|m| m.id.clone()).ok_or_else(|| anyhow::anyhow!("This agent is no longer in the team."))?)),
                Some(_) => Some(None),
                None => None,
            };
            let x = tasks.iter_mut().find(|x| x.id == n).ok_or_else(|| anyhow::anyhow!("This task is no longer on the board."))?;
            ensure!(x.state != Step::Done || a["first"].is_boolean(), "This task is already done. Add a new one for what should be different.");
            let was = (x.title.clone(), x.detail.clone());
            if let Some(s) = a["title"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                x.title = clip(s, 120);
            }
            if let Some(s) = a["detail"].as_str() {
                x.detail = s.trim().into();
            }
            if a["needs"].is_array() {
                x.needs = numbers(&a["needs"]).into_iter().filter(|m| *m != n).collect();
            }
            if let Some(w) = wanted {
                x.wanted = w;
            }
            if let Some(f) = a["first"].as_bool() {
                x.first = f;
            }
            if x.detail.is_empty() {
                x.detail = x.title.clone();
            }
            let text_changed = was != (x.title.clone(), x.detail.clone());
            if x.state == Step::Stuck && text_changed {
                (x.state, x.note) = (Step::Open, format!("It was tried before and got stuck: {}\nThe user changed the task since then.", x.note));
            }
            let (x, owner) = (x.clone(), x.owner.clone().filter(|_| x.state == Step::Working));
            Team::check(&tasks, &t.past).map_err(anyhow::Error::msg)?;
            t.tasks = tasks;
            if new {
                t.next = n + 1;
                if t.last.state != Step::Open {
                    (t.last.state, t.last.since) = (Step::Open, 0);
                }
                if t.state == State::Done {
                    (t.state, t.landed) = (State::Working, None);
                }
            }
            if new || text_changed {
                t.post("user", owner.as_ref().unwrap_or(&lead), "say", n, &format!("{} #{n}: {}", if new { "New task" } else { "Changed" }, x.title));
            }
            let text = if new { format!("The user put a new task on the board: #{n} \"{}\".\n{}\nIt's handed out like the others. Change the plan if something should happen before or after it.", x.title, x.detail) } else if text_changed { format!("The user changed #{n}. It's now:\n\n{}\n\n{}", x.title, x.detail) } else { String::new() };
            anyhow::Ok((lead, owner.filter(|_| text_changed).map(|o| (o, false)), text, false))
        })?;
        Self::moved(d);
        if let Some((o, gone)) = owner {
            self.tell_member(d, &o, &if gone { "The user took your task off the board. Stop working on it and end your message. The next one comes by itself.".into() } else { text.clone() }, !gone);
            if gone {
                let _ = self.wind_down(&o, true);
            }
        }
        if !text.is_empty() {
            self.tell_member(d, &lead, &text, wake);
        }
        self.team_step(d);
        Ok(())
    }

    fn set_member(self: &Arc<Self>, d: &Arc<Desk>, who: &str, a: &Value, by: &str) -> anyhow::Result<()> {
        let l = self.open(who)?;
        let about = self.change(d, |t| {
            if let Some(n) = a["name"].as_str().map(str::trim).filter(|n| !n.is_empty()) {
                let n = clip(n, 24);
                let taken = ["lead", "all", "user", "orchestrator"].contains(&n.to_lowercase().as_str()) || t.members.iter().any(|m| m.id != who && !m.gone && m.name.eq_ignore_ascii_case(&n));
                let m = t.member_mut(who).ok_or_else(|| anyhow::anyhow!("This agent is no longer in the team."))?;
                if !m.lead && m.name != n {
                    ensure!(!taken, "There is already somebody called {n} in this team.");
                    m.name = n;
                }
            }
            let m = t.member_mut(who).ok_or_else(|| anyhow::anyhow!("This agent is no longer in the team."))?;
            let about = a["about"].as_str().map(str::trim).filter(|x| *x != m.about).map(String::from);
            if let Some(x) = &about {
                m.about = clip(x, 4000);
            }
            anyhow::Ok(about)
        })?;
        let name = d.team.lock().unwrap().name_of(who);
        let fits = a["effort"].as_str().map(String::from);
        l.with(|s| {
            if s.meta.title != name || about.is_some() {
                s.meta.title = name;
                // Read again with the next turn.
                s.meta.system.clear();
            }
            if let Some(m) = a["model"].as_str().filter(|m| !m.is_empty()) {
                s.meta.model = m.into();
            }
            if let Some(e) = fits {
                s.meta.effort = e;
            }
        });
        self.show_meta(&l);
        if let Some(x) = about.filter(|_| l.is_running()) {
            self.tell_member(d, who, &format!("{by} changed what you're here for: {}", if x.is_empty() { "(nothing)" } else { &x }), false);
        }
        self.show_team(d);
        Ok(())
    }

    async fn delete_team(self: &Arc<Self>, d: &Arc<Desk>) -> anyhow::Result<()> {
        let (ids, project) = self.change(d, |t| {
            (t.state, t.note) = (State::Paused, PAUSED.into());
            (t.members.iter().rev().map(|m| m.id.clone()).collect::<Vec<_>>(), t.project.clone())
        });
        for id in &ids {
            self.stop(id);
        }
        for _ in 0..100 {
            if !ids.iter().any(|id| self.open(id).is_ok_and(|l| l.is_running())) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let _one = d.turn.lock().await;
        for id in &ids {
            if let Ok(l) = self.open(id) {
                let branch = l.peek(|s| s.meta.copy.clone().filter(|_| s.meta.team.as_ref().is_some_and(|t| !t.lead)));
                self.delete(id, true).await?;
                if let Some(c) = branch {
                    git::drop_branch(Path::new(&project), &c.branch).await;
                }
            }
        }
        git::drop_states(Path::new(&project), &d.id).await;
        self.teams.lock().unwrap().remove(&d.id);
        let _ = std::fs::remove_file(past_file(&d.id));
        std::fs::remove_file(folder().join(format!("{}.json", d.id)))?;
        Ok(())
    }
}

const PAUSED: &str = "You paused the team.";
/// How the note begins when nothing can go on without the user. The team then goes on by itself once they have done it.
const WAITS: &str = "Everything that’s left waits for you.";
const CLOSED: &str = "Ghost was closed while the team worked.";

impl Desk {
    fn new(t: Team) -> Self {
        Desk { id: t.id.clone(), team: Mutex::new(t), now: Default::default(), turn: Default::default(), checks: Default::default(), told: Default::default(), quiet: Default::default(), since: Default::default() }
    }
}

fn money(n: f64) -> String {
    if n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n:.2}") }
}

fn list(files: &[String]) -> String {
    match files {
        [one] => one.clone(),
        [all @ .., last] if files.len() <= 4 => format!("{} and {last}", all.join(", ")),
        _ => format!("{} and {} other files", files[..3.min(files.len())].join(", "), files.len().saturating_sub(3)),
    }
}

/// "#1 to #7, #9": many numbers in a few words.
fn ranges(mut all: Vec<u32>) -> String {
    all.sort_unstable();
    let mut out: Vec<(u32, u32)> = vec![];
    for n in all {
        match out.last_mut() {
            Some(l) if l.1 + 1 == n => l.1 = n,
            _ => out.push((n, n)),
        }
    }
    out.iter().map(|(a, b)| if a == b { format!("#{a}") } else { format!("#{a} to #{b}") }).collect::<Vec<_>>().join(", ")
}

/// What an agent said last, for whoever goes on with its work.
fn last_words(l: &Live) -> String {
    let said = l.peek(|s| s.entries.iter().rev().take(40).find_map(|e| if let Entry::Assistant { text, .. } = e { Some(text.trim().to_string()).filter(|t| !t.is_empty()) } else { None }));
    said.map(|t| format!("Their last words: {}", clip(&t, 2000))).unwrap_or_default()
}

/// What a tool call is, in a few words for the map.
fn doing(name: &str, a: &Value) -> String {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let file = || { let p = s("path"); Path::new(&p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(p) };
    let t = match name {
        "read" => format!("Reads {}", file()),
        "edit" | "write" => format!("Writes {}", file()),
        "grep" | "glob" => format!("Looks for {}", s("pattern")),
        "shell" => s("about"),
        "process" => "Waits for a command".into(),
        "fetch" => format!("Reads {}", s("url").trim_start_matches("https://").trim_start_matches("www.")),
        "search" => format!("Searches: {}", s("query")),
        "browser" => "Uses the browser".into(),
        "screen" => "Uses a window".into(),
        "agent" => s("title"),
        "skill" => format!("Reads a guide {}", s("name")),
        "ask" => "Asks you".into(),
        "plan" => "Plans its steps".into(),
        "remember" | "recall" => "Looks at its notes".into(),
        "team" => match a["action"].as_str().unwrap_or("") {
            "plan" => "Plans the tasks".into(),
            "look" => format!("Checks #{}", number(&a["task"]).unwrap_or(0)),
            "accept" => format!("Accepts #{}", number(&a["task"]).unwrap_or(0)),
            "back" => format!("Sends #{} back", number(&a["task"]).unwrap_or(0)),
            "tell" => format!("Writes to {}", s("to")),
            "done" => "Hands in its task".into(),
            "stuck" => "Is stuck".into(),
            "need" => "Asks you for something".into(),
            "set" => "Adapts the team".into(),
            "finish" => "Brings the result home".into(),
            _ => "Looks at the board".into(),
        },
        n => n.rsplit("__").next().unwrap_or(n).replace('_', " "),
    };
    clip(&t.split_whitespace().collect::<Vec<_>>().join(" "), 90)
}

/// A message with the facts about the folder, which the first one of every task needs.
async fn with_context(e: &Arc<Engine>, session: &str, text: &str) -> String {
    let Ok(l) = e.open(session) else { return text.into() };
    let meta = l.peek(|s| s.meta.clone());
    format!("{text}\n\n<context>\n{}\n</context>", crate::instructions::context(&meta, true, "").await)
}

/// Whether a session belongs to a team. Those are shown with their team, not among the others.
pub(crate) fn is_member(m: &history::Meta) -> bool {
    m.team.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: u32, needs: &[u32], state: Step) -> Task {
        Task { id, title: format!("T{id}"), needs: needs.into(), state, ..Default::default() }
    }
    fn team(tasks: Vec<Task>, agents: &[&str]) -> Team {
        let mut members = vec![Member { id: "lead".into(), name: "Orchestrator".into(), lead: true, ..Default::default() }];
        members.extend(agents.iter().map(|a| Member { id: a.to_lowercase(), name: a.to_string(), ..Default::default() }));
        Team { tasks, members, ..Default::default() }
    }
    fn to(t: &Team) -> Option<(String, u32)> {
        t.next(|_| true)
    }

    #[test]
    fn the_longest_way_goes_first() {
        use Step::*;
        let t = team(vec![task(1, &[], Open), task(2, &[], Open), task(3, &[2], Open), task(4, &[3], Open)], &["Mia"]);
        assert_eq!(to(&t), Some(("mia".into(), 2)));
        assert_eq!((t.behind(1), t.behind(2), t.behind(4)), (0, 2, 0));
        // What the user puts first goes before it, and what was sent back goes before something new.
        let mut a = t.clone();
        a.tasks[0].first = true;
        assert_eq!(to(&a).unwrap().1, 1);
        let mut b = t.clone();
        b.tasks[0].tries = 1;
        assert_eq!(to(&b).unwrap().1, 1);
        // Nothing can begin that still needs something.
        let c = team(vec![task(1, &[], Working), task(2, &[1], Open)], &["Mia"]);
        assert_eq!(to(&c), None);
        // What it needed was taken off the board.
        assert_eq!(to(&team(vec![task(2, &[1], Open)], &["Mia"])).unwrap().1, 2);
    }

    #[test]
    fn a_task_goes_to_who_knows_it_best() {
        use Step::*;
        let mut t = team(vec![task(1, &[], Done), task(2, &[1], Open)], &["Mia", "Leo", "Ada"]);
        t.members[2].did = vec![1];
        assert_eq!(to(&t).unwrap().0, "leo");
        // It was Ada's before.
        t.tasks[1].owner = Some("ada".into());
        assert_eq!(to(&t).unwrap().0, "ada");
        // The one the user chose, even if they're busy. Then it waits for them.
        t.tasks[1].wanted = Some("mia".into());
        assert_eq!(to(&t).unwrap().0, "mia");
        t.members[1].task = Some(9);
        assert_eq!(to(&t), None);
        // Who leaves isn't waited for.
        t.members[1].leaving = true;
        assert_eq!(to(&t).unwrap().0, "ada");
        t.members.iter_mut().for_each(|m| m.held = true);
        assert_eq!(to(&t), None);
    }

    #[test]
    fn a_plan_has_to_work_out() {
        use Step::*;
        assert!(Team::check(&[task(1, &[], Open), task(2, &[1], Open), task(3, &[1, 2], Open)], &[]).is_ok());
        assert_eq!(Team::check(&[task(1, &[7], Open)], &[]).unwrap_err(), "#1 needs #7, which isn't on the board.");
        // One of a finished stage is there, and done.
        assert!(Team::check(&[task(8, &[7], Open)], &[task(7, &[], Done)]).is_ok());
        let e = Team::check(&[task(1, &[], Open), task(2, &[3], Open), task(3, &[2], Open), task(4, &[3], Open)], &[]).unwrap_err();
        assert!(e.contains("#2, #3, #4") && !e.contains("#1"), "{e}");
    }

    #[test]
    fn the_board_in_words() {
        use Step::*;
        let mut t = team(vec![task(1, &[], Done), task(2, &[1], Working), task(3, &[2], Open), task(4, &[], Open)], &["Mia", "Leo"]);
        t.tasks[0].owner = Some("leo".into());
        t.tasks[1].owner = Some("mia".into());
        t.members[1].task = Some(2);
        assert_eq!(t.board(), "1 of 4 tasks done.\n#1 T1 (done by Leo)\n#2 T2 (Mia works on it)\n#3 T3 (needs #2)\n#4 T4 (ready)\nWithout a task: Leo.");
        assert_eq!(short("Build a tide clock: round, green. And more"), "Build a tide clock");
        assert_eq!(short("\n\nMake every page of the shop quick and good to use on a small phone screen"), "Make every page of the shop quick and good to…");
        assert_eq!(list(&["a".into(), "b".into(), "c".into()]), "a, b and c");
        assert_eq!(doing("team", &json!({"action": "look", "task": "#4"})), "Checks #4");
        assert_eq!(doing("write", &json!({"path": "src\\clock\\dial.rs"})), "Writes dial.rs");
    }

    #[test]
    fn stages_one_after_the_other() {
        use Step::*;
        let mut t = team(vec![], &["Mia"]);
        let road = |t: &Team, v: Value| t.new_road(&v).unwrap();
        assert_eq!(road(&t, json!([])), None);
        assert_eq!(road(&t, Value::Null), None);
        t.stages = road(&t, json!([{"text": "It boots", "done_when": "Done when the shell answers."}, {"text": "Windows open", "done_when": "Notepad shows a file"}, "Ship it"])).unwrap();
        assert_eq!(t.stage_line(), "Stage 1 of 3: It boots. Done when the shell answers.");
        assert!(t.goes_on());
        t.tasks = vec![task(1, &[], Done), task(2, &[1], Done)];
        (t.ms, t.last.report) = (5000, "It boots in 3 seconds.".into());
        t.end_stage(Some(Landed { commits: 2, ..Default::default() }));
        t.fold();
        assert_eq!((t.stage(), t.stages[0].tasks.clone(), t.stages[0].ms, t.leg_ms, t.tasks.len(), t.past.len()), (Some(1), vec![1, 2], 5000, 5000, 0, 2));
        assert!(t.road().starts_with("1. It boots (done, tasks #1 to #2): It boots in 3 seconds.\n2. Windows open (now). Done when Notepad shows a file."), "{}", t.road());
        // A task of a new stage can build on an old one, which counts as done.
        t.tasks = vec![task(3, &[2], Open)];
        assert_eq!(to(&t).unwrap().1, 3);
        assert_eq!(t.board(), "Stage 2 of 3: Windows open. Done when Notepad shows a file.\n0 of 1 tasks done in this stage.\n#3 T3 (ready)\nWithout a task: Mia.");
        // What is done stays, and a line that is left out does too.
        let new = road(&t, json!([{"text": "it boots"}, {"text": "Windows open"}, {"text": "Sound", "done_when": "a tone plays"}])).unwrap();
        assert_eq!(new.iter().map(|s| (s.text.as_str(), s.done, s.done_when.as_str())).collect::<Vec<_>>(), [("It boots", true, "the shell answers"), ("Windows open", false, "Notepad shows a file"), ("Sound", false, "a tone plays")]);
        assert!(t.new_road(&json!([{"text": "Windows open", "status": "done"}])).unwrap_err().to_string().contains("Call finish"));
        assert!(t.new_road(&json!([{"text": "A"}, {"text": "a"}])).is_err());
        t.end_stage(None);
        t.end_stage(None);
        t.end_stage(None);
        assert!(t.stage().is_none() && !t.goes_on() && t.stage_line().is_empty());
    }

    #[test]
    fn how_many_agents_there_may_be() {
        let mut t = team(vec![], &["Mia", "Leo"]);
        // As long as the user hasn't said anything, it stays as it is, also in teams from before.
        assert_eq!(t.range(), (1, 2));
        assert!(t.may_have(3).unwrap_err().starts_with("The user allows 2 agents at most, and that would make 3."));
        assert!(t.may_have(1).is_ok());
        (t.few, t.many) = (2, 4);
        assert!(t.may_have(4).is_ok() && t.may_have(5).is_err());
        assert!(t.may_have(1).unwrap_err().starts_with("The user wants at least 2 agents in the team, and that would leave 1."));
        // The user went further by hand. Then it may come back, but not go on in that direction.
        (t.few, t.many) = (1, 1);
        assert!(t.may_have(2).is_ok() && t.may_have(1).is_ok() && t.may_have(3).is_err());
    }

    #[test]
    fn the_users_words_stay() {
        let mut t = team(vec![], &["Mia"]);
        t.goal = "A clock".into();
        assert_eq!(t.whole_goal(), "A clock");
        (t.first_goal, t.goal) = (t.goal.clone(), "A clock with hands that shows the local time".into());
        assert!(t.whole_goal().starts_with("A clock with hands") && t.whole_goal().ends_with("\n\nA clock"));
        t.changed(Change { what: "check".into(), after: "npm test".into(), why: "So nothing breaks.".into(), ..Default::default() });
        t.changed(Change { what: "add".into(), name: "Zoe".into(), ..Default::default() });
        assert_eq!((t.changes[1].n, t.posts[0].kind.as_str(), t.posts[0].text.as_str(), t.changes[1].said().as_str()), (2, "set", "Set the team’s check: npm test\nSo nothing breaks.", "Added Zoe to the team."));
    }

    #[test]
    fn what_waits_for_the_user() {
        use Step::*;
        let mut t = team(vec![task(1, &[], Open), task(2, &[1], Open), task(3, &[], Done)], &["Mia"]);
        assert!(!t.waits_for_user());
        let n = t.want("mia", "Sign in to Steam");
        assert_eq!((n, t.want("lead", " sign in to steam "), t.want("lead", "Plug in the phone")), (1, 1, 2));
        t.tasks[0].user = n;
        assert!(t.waits_for_user() && to(&t).is_none());
        assert!(t.board().contains("#1 T1 (waits for the user, request 1)") && t.board().ends_with("Request 1 to the user, still open: Sign in to Steam\nRequest 2 to the user, still open: Plug in the phone"));
        t.tasks.push(task(4, &[], Open));
        assert!(!t.waits_for_user());
        assert_eq!(to(&t).unwrap().1, 4);
        t.tasks[3].state = Review;
        assert!(!t.waits_for_user());
    }

    #[test]
    fn a_long_board_stays_short() {
        let mut t = team((1..=300).map(|i| Task { ended: i as i64, ..task(i, &[], Step::Done) }).collect(), &[]);
        t.tasks.push(task(301, &[], Step::Open));
        assert!(t.board().starts_with("300 of 301 tasks done.\nDone before and accepted: #1 to #292.\n#293 T293 (done by "), "{}", t.board());
        assert!(t.board().len() < 600);
        assert_eq!(ranges(vec![4, 1, 2, 9, 3, 7, 8]), "#1 to #4, #7 to #9");
    }

    #[test]
    fn old_messages_go_in_time() {
        let mut t = team(vec![], &[]);
        (0..POSTS + 5).for_each(|i| t.post("", "all", "say", 0, &i.to_string()));
        assert!(t.posts.len() <= POSTS && t.posts.last().unwrap().n as usize == POSTS + 5);
    }
}
