//! What happened in a session, stored as one JSON line per event and never rewritten while the session grows.
//! Requests are built from it, so an unchanged history means an unchanged prefix and a cache hit.

use crate::config::{replace, write_atomic, Mode};
use crate::util::{home, now_ms};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Usage {
    pub input: u64,
    pub cached: u64,
    pub output: u64,
    /// The part of `input` that was put into the cache, which some services charge extra for.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub written: u64,
    #[serde(default)]
    pub cost: f64,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// The answer as the service sent it. Some want exactly this back, for example with signed thoughts.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Native {
    /// The model it came from, as "service:model".
    pub by: String,
    pub data: Value,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FileStat {
    pub path: String,
    pub added: u32,
    pub removed: u32,
    /// "added", "modified" or "deleted"
    pub kind: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Entry {
    User {
        id: String,
        ts: i64,
        text: String,
        #[serde(default)]
        images: Vec<String>,
        /// The pictures as the user gave them. `images` can hold smaller versions for the model.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        files: Vec<String>,
        /// Facts Ghost adds for the model: date, mode, git state.
        #[serde(default)]
        context: String,
        /// Written by the harness, not by the person.
        #[serde(default)]
        auto: bool,
        #[serde(default)]
        checkpoint: Option<String>,
    },
    Assistant {
        id: String,
        ts: i64,
        reasoning: String,
        text: String,
        calls: Vec<ToolCall>,
        #[serde(default)]
        usage: Usage,
        #[serde(default)]
        stopped: bool,
        #[serde(default)]
        think_ms: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        native: Option<Native>,
    },
    Tool {
        id: String,
        ts: i64,
        call_id: String,
        name: String,
        ok: bool,
        output: String,
        #[serde(default)]
        images: Vec<String>,
        /// Extra detail for the interface only.
        #[serde(default)]
        view: Value,
        #[serde(default)]
        ms: u64,
    },
    Summary { id: String, ts: i64, text: String, /** The files whose content it holds, for the interface. */ #[serde(default)] kept: Vec<String> },
    /// Marks the end of a turn, for the review pane and undo.
    Turn { id: String, ts: i64, ms: u64, before: Option<String>, after: Option<String>, files: Vec<FileStat>, #[serde(default)] cost: f64, /** Why this turn can't be undone, if it may have changed files. */ #[serde(default)] no_undo: Option<String>, /** The Pro plan's receipt for this turn (what it cost and what is left), when it ran on Pro. */ #[serde(default)] pro: Option<crate::pro::ProUse> },
    Error { id: String, ts: i64, text: String },
}

impl Entry {
    pub fn id(&self) -> &str {
        match self {
            Entry::User { id, .. } | Entry::Assistant { id, .. } | Entry::Tool { id, .. } | Entry::Summary { id, .. } | Entry::Turn { id, .. } | Entry::Error { id, .. } => id,
        }
    }

    pub fn ts(&self) -> i64 {
        match self {
            Entry::User { ts, .. } | Entry::Assistant { ts, .. } | Entry::Tool { ts, .. } | Entry::Summary { ts, .. } | Entry::Turn { ts, .. } | Entry::Error { ts, .. } => *ts,
        }
    }

    /// For the interface, which has no use for the service's own form.
    pub fn plain(&self) -> Self {
        let mut e = self.clone();
        if let Entry::Assistant { native, .. } = &mut e {
            *native = None;
        }
        e
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PlanItem {
    pub text: String,
    /// "todo", "doing" or "done"
    pub status: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Meta {
    pub id: String,
    pub title: String,
    pub project: String,
    pub created: i64,
    pub updated: i64,
    pub model: String,
    pub effort: String,
    pub mode: Mode,
    pub pinned: bool,
    pub archived: bool,
    pub plan: Vec<PlanItem>,
    /// The road map of work that takes many task lists.
    pub stages: Vec<crate::road::Stage>,
    /// A number the agent chose to see whether the goal comes nearer.
    pub score: Option<crate::score::Score>,
    /// The commits since something was last achieved.
    pub pace: crate::pace::Pace,
    /// How many task lists there were while there was no road map.
    pub lists: u32,
    pub total: Usage,
    /// Size of the last request, which is how full the context is.
    pub context: u64,
    /// Fixed at the start so the cached prefix never changes.
    pub system: String,
    pub tools: Vec<Value>,
    /// The working notes the model knows, as a number that changes with them.
    pub noted: u64,
    /// The version of Ghost those two are from.
    pub made: String,
    /// The model has seen something secret, so sites need the user's OK from then on.
    pub secrets: bool,
    /// The state before a turn that hasn't ended yet. Left over after a crash.
    pub unfinished: Option<String>,
    /// Set when the session works in its own copy of the project. `project` is then the folder in the copy.
    pub copy: Option<crate::git::Copy>,
    /// The user is asleep, and the agent goes on until it calls `finish`.
    pub away: Option<Away>,
    /// What the last night brought, until the user has read it.
    pub slept: Option<crate::night::Slept>,
    /// Set for the members of a team.
    pub team: Option<crate::team::Seat>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Away {
    pub since: i64,
    /// What has to be reached, in the user's words. Empty for everything they asked for.
    pub goal: String,
    /// What it may cost at most in dollars, 0 for no limit.
    pub limit: f64,
    /// What the session had cost before.
    pub start: f64,
    /// How often the agent stopped and was sent on.
    pub rounds: u32,
    /// Until when it waits, for example because the provider can't be reached.
    pub rest: i64,
    /// What it needs from the user while it waits, in its words.
    pub need: String,
}

impl Meta {
    /// The folder the user chose. Memory and permissions belong to it, also while the work happens in a copy.
    pub fn home(&self) -> &str {
        if let Some(t) = &self.team {
            return &t.home;
        }
        self.copy.as_ref().map_or(&self.project, |c| &c.of)
    }

    /// Books the working time that has passed. The clocks then run on, or stand still.
    pub fn tick(&mut self, working: bool) {
        crate::road::tick(&mut self.stages, working);
        self.pace.tick(working);
        if let Some(s) = &mut self.score {
            s.tick(working);
        }
    }
}

pub struct Session {
    pub meta: Meta,
    pub entries: Vec<Entry>,
    /// When the safe copy of `meta` was last written.
    safe: std::cell::Cell<Option<Instant>>,
    /// The log ends in the middle of a line, which the next one mustn't be glued to.
    torn: bool,
}

/// `meta.json` is written several times in every step, too often to wait for the disk each time. After a power cut it can
/// be empty, so now and then a second one is written that surely arrives.
const SAFE: &str = "meta.safe.json";
const SAFE_GAP: Duration = Duration::from_secs(60);

pub fn dir(id: &str) -> PathBuf {
    home().join("sessions").join(id)
}

impl Session {
    pub fn load(id: &str) -> anyhow::Result<Self> {
        let dir = dir(id);
        let mut meta = read_meta(&dir).ok_or_else(|| anyhow::anyhow!("This session is no longer there."))?;
        // Nothing starts to work by itself after the app was closed.
        meta.away = None;
        meta.tick(false);
        let log = std::fs::read(dir.join("log.jsonl")).unwrap_or_default();
        let mut entries: Vec<Entry> = whole(&log).collect();
        close_open_calls(&mut entries);
        Ok(Self { torn: log.last().is_some_and(|b| *b != b'\n'), ..Self::new(meta, entries) })
    }

    pub fn new(meta: Meta, entries: Vec<Entry>) -> Self {
        Self { meta, entries, safe: Default::default(), torn: false }
    }

    pub fn save_meta(&self) -> anyhow::Result<()> {
        let dir = dir(&self.meta.id);
        std::fs::create_dir_all(&dir)?;
        let data = serde_json::to_vec(&self.meta)?;
        if self.safe.get().is_none_or(|t| t.elapsed() > SAFE_GAP) {
            replace(&dir.join(SAFE), &data, true)?;
            self.safe.set(Some(Instant::now()));
        }
        replace(&dir.join("meta.json"), &data, false)
    }

    pub fn push(&mut self, entry: Entry) -> anyhow::Result<()> {
        std::fs::create_dir_all(dir(&self.meta.id))?;
        let mut line = serde_json::to_vec(&entry)?;
        line.push(b'\n');
        if std::mem::take(&mut self.torn) {
            line.insert(0, b'\n');
        }
        let mut log = std::fs::OpenOptions::new().create(true).append(true).open(dir(&self.meta.id).join("log.jsonl"))?;
        log.write_all(&line)?;
        // What the user wrote, and where the work stood at the end, shouldn't be lost with the power.
        if matches!(entry, Entry::User { .. } | Entry::Summary { .. } | Entry::Turn { .. }) {
            log.sync_data()?;
            self.safe.set(None);
        }
        self.entries.push(entry);
        self.meta.updated = now_ms();
        self.save_meta()
    }

    /// Drops everything from the given entry on. Used by rewind.
    pub fn truncate_at(&mut self, id: &str) -> anyhow::Result<Vec<Entry>> {
        let at = self.entries.iter().position(|e| e.id() == id).ok_or_else(|| anyhow::anyhow!("that message is no longer in the session"))?;
        let cut = self.entries.split_off(at);
        self.save_all()?;
        Ok(cut)
    }

    /// Writes everything new, instead of adding a line.
    pub fn save_all(&self) -> anyhow::Result<()> {
        let mut data = Vec::new();
        for e in &self.entries {
            serde_json::to_writer(&mut data, e)?;
            data.push(b'\n');
        }
        std::fs::create_dir_all(dir(&self.meta.id))?;
        write_atomic(&dir(&self.meta.id).join("log.jsonl"), &data)?;
        self.safe.set(None);
        self.save_meta()
    }

    /// The conversation to read or pass on, with one line for each step.
    pub fn markdown(&self) -> String {
        let mut out = format!("# {}\n", self.meta.title);
        for e in &self.entries {
            match e {
                Entry::User { text, images, auto: false, .. } => {
                    out.push_str(&format!("\n## You\n\n{}\n", text.trim()));
                    if !images.is_empty() {
                        out.push_str(&format!("\n({} picture{})\n", images.len(), if images.len() == 1 { "" } else { "s" }));
                    }
                    out.push_str("\n## Ghost\n");
                }
                Entry::Assistant { text, calls, .. } => {
                    if !text.trim().is_empty() {
                        out.push_str(&format!("\n{}\n", text.trim()));
                    }
                    if !calls.is_empty() {
                        out.push('\n');
                    }
                    for c in calls.iter().filter(|c| c.name != "plan") {
                        let a: Value = serde_json::from_str(&c.args).unwrap_or_default();
                        let what = ["about", "path", "title", "query", "url", "pattern", "question", "name", "action"].iter().find_map(|k| a[k].as_str()).unwrap_or("");
                        out.push_str(&format!("- `{}` {}\n", c.name, crate::util::clip(&what.replace('\n', " "), 160)));
                    }
                }
                Entry::Summary { .. } => out.push_str("\n(The conversation was condensed here.)\n"),
                Entry::Error { text, .. } => out.push_str(&format!("\n> {}\n", text.replace('\n', "\n> "))),
                _ => {}
            }
        }
        out
    }
}

/// The lines of a log that are whole. A crash can leave half a line, and a power cut also zeros or rubbish.
fn whole(log: &[u8]) -> impl Iterator<Item = Entry> + '_ {
    log.split(|b| *b == b'\n').filter_map(|l| {
        let from = l.iter().position(|b| *b != 0)?;
        serde_json::from_slice(&l[from..]).ok()
    })
}

/// What is known about a session. If its file was damaged, the safe copy counts, and without one what the log still tells.
fn read_meta(dir: &Path) -> Option<Meta> {
    let read = |name: &str| serde_json::from_slice::<Meta>(&std::fs::read(dir.join(name)).ok()?).ok().filter(|m| !m.id.is_empty());
    // While it's being replaced it can't be read for a moment.
    for _ in 0..3 {
        if let Some(m) = read("meta.json") {
            return Some(m);
        }
        if !dir.join("meta.json").exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    if let Some(m) = read(SAFE) {
        return Some(m);
    }
    let log = std::fs::read(dir.join("log.jsonl")).ok()?;
    let entries: Vec<Entry> = whole(&log).collect();
    let (first, last) = (entries.first()?, entries.last()?);
    let mut m = Meta { id: dir.file_name()?.to_string_lossy().into(), title: "Recovered session".into(), created: first.ts(), updated: last.ts(), ..Default::default() };
    for e in &entries {
        match e {
            Entry::User { text, context, auto: false, .. } if m.project.is_empty() => {
                m.title = crate::util::clip(text.lines().next().unwrap_or("").trim(), 60);
                m.project = context.lines().find_map(|l| l.strip_prefix("Project folder: ")).unwrap_or("").into();
            }
            Entry::Turn { cost, .. } => m.total.cost += cost,
            _ => {}
        }
    }
    // Reading the whole log for every look at the list would be slow.
    let _ = replace(&dir.join(SAFE), &serde_json::to_vec(&m).ok()?, true);
    Some(m)
}

/// Sessions whose conversation contains the words, newest first, each with the place it was found.
pub fn search(words: &str) -> Vec<(String, String)> {
    let want = words.trim().to_lowercase();
    let mut out = vec![];
    if want.is_empty() {
        return out;
    }
    for m in list().into_iter().filter(|m| m.team.is_none()) {
        let Ok(log) = std::fs::read(dir(&m.id).join("log.jsonl")) else { continue };
        let log = String::from_utf8_lossy(&log);
        let hit = log.lines().rev().filter(|l| l.starts_with("{\"type\":\"user\"") || l.starts_with("{\"type\":\"assistant\"")).find_map(|l| {
            let text = match serde_json::from_str(l).ok()? {
                Entry::User { text, auto: false, .. } | Entry::Assistant { text, .. } => text,
                _ => return None,
            };
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            // Lowercase can have another length, so the place is only a good guess, moved to a whole character.
            let at = text.to_lowercase().find(&want)?;
            let from = crate::util::floor_char(&text, at.saturating_sub(24));
            Some(format!("{}{}", if from > 0 { "…" } else { "" }, crate::util::clip(&text[from..], 110)))
        });
        if let Some(h) = hit {
            out.push((m.id, h));
            if out.len() >= 30 {
                break;
            }
        }
    }
    out
}

/// What the sessions on this computer cost today, in the last seven days and in this month.
pub fn spent() -> [f64; 3] {
    use chrono::{Datelike, Local, TimeZone};
    let now = Local::now();
    let midnight = Local.from_local_datetime(&now.date_naive().and_hms_opt(0, 0, 0).unwrap_or_default()).earliest().unwrap_or(now);
    let from = [midnight, midnight - chrono::Duration::days(6), midnight - chrono::Duration::days(now.day0() as i64)].map(|t| t.timestamp_millis());
    let mut sum = [0.0; 3];
    for m in list().into_iter().take_while(|m| m.updated >= from[1].min(from[2])) {
        let log = std::fs::read(dir(&m.id).join("log.jsonl")).unwrap_or_default();
        for l in String::from_utf8_lossy(&log).lines().filter(|l| l.starts_with("{\"type\":\"turn\"")) {
            if let Ok(Entry::Turn { ts, cost, .. }) = serde_json::from_str(l) {
                (0..3).filter(|i| ts >= from[*i]).for_each(|i| sum[i] += cost);
            }
        }
    }
    sum
}

pub fn list() -> Vec<Meta> {
    let mut all: Vec<Meta> = std::fs::read_dir(home().join("sessions"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|d| read_meta(&d.path()))
        .map(|mut m: Meta| {
            // The list doesn't need these, and they are large.
            m.system.clear();
            m.tools.clear();
            m
        })
        .collect();
    all.sort_by_key(|m| std::cmp::Reverse(m.updated));
    all
}

/// The API rejects a tool call without a result, so a run that died midway gets one here.
pub fn close_open_calls(entries: &mut Vec<Entry>) {
    let Some(at) = entries.iter().rposition(|e| matches!(e, Entry::Assistant { calls, .. } if !calls.is_empty())) else { return };
    let Entry::Assistant { calls, ts, .. } = entries[at].clone() else { return };
    let mut end = at + 1;
    while matches!(entries.get(end), Some(Entry::Tool { .. })) {
        end += 1;
    }
    for call in calls {
        let answered = entries[at + 1..end].iter().any(|e| matches!(e, Entry::Tool { call_id, .. } if *call_id == call.id));
        if !answered {
            entries.insert(
                end,
                Entry::Tool { id: format!("closed_{}", call.id), ts, call_id: call.id, name: call.name, ok: false, output: "Interrupted before it finished.".into(), images: vec![], view: Value::Null, ms: 0 },
            );
            end += 1;
        }
    }
}

/// How a request treats pictures.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pictures {
    /// Inside the tool result, as DeepSeek documents it.
    InTool,
    /// In a user message after the results, for servers that refuse the above.
    AfterTool,
    /// Left out, for models that can't see.
    None,
}

/// Newest pictures are kept up to this many. Dropping happens in large steps, because every drop costs a cache miss.
const KEEP_PICTURES: usize = 60;
/// As many go at once, so 20 stay.
const DROP_PICTURES: usize = 40;

pub enum Part {
    Text(String),
    /// A picture: its type, such as "image/png", and its data in base64.
    Picture(&'static str, String),
}

/// One step of the conversation as the model should see it, before it takes the form of a certain service.
pub enum Step<'a> {
    User(Vec<Part>),
    Assistant { reasoning: &'a str, text: &'a str, calls: &'a [ToolCall], native: Option<&'a Native> },
    Tool { call: &'a str, name: &'a str, ok: bool, parts: Vec<Part> },
}

fn picture(path: &str) -> Part {
    let read = || {
        let bytes = std::fs::read(path).ok()?;
        let kind = match image::guess_format(&bytes).ok()? {
            image::ImageFormat::Png => "image/png",
            image::ImageFormat::WebP => "image/webp",
            image::ImageFormat::Gif => "image/gif",
            _ => "image/jpeg",
        };
        Some(Part::Picture(kind, base64::engine::general_purpose::STANDARD.encode(bytes)))
    };
    read().unwrap_or_else(|| Part::Text("[The picture is missing.]".into()))
}

/// The conversation since the last summary. The first part of each message is its text.
pub fn flow(entries: &[Entry], pictures: Pictures) -> Vec<Step<'_>> {
    let start = entries.iter().rposition(|e| matches!(e, Entry::Summary { .. })).unwrap_or(0);
    let live = &entries[start..];
    let total: usize = live.iter().map(|e| if let Entry::Tool { images, .. } | Entry::User { images, .. } = e { images.len() } else { 0 }).sum();
    let mut skip = if total > KEEP_PICTURES { (total - KEEP_PICTURES).div_ceil(DROP_PICTURES) * DROP_PICTURES } else { 0 };
    let mut attach = |text: String, images: &[String]| -> Vec<Part> {
        if !images.is_empty() && pictures == Pictures::None {
            return vec![Part::Text(format!("{text}\n[This model can't view images.]"))];
        }
        let mut parts = vec![Part::Text(text)];
        for path in images {
            parts.push(if skip > 0 {
                skip -= 1;
                Part::Text("[An older picture was removed here.]".into())
            } else {
                picture(path)
            });
        }
        parts
    };
    live.iter()
        .filter_map(|e| {
            Some(match e {
                Entry::User { text, images, context, .. } => Step::User(attach(if context.is_empty() { text.clone() } else { format!("{text}\n\n<context>\n{context}\n</context>") }, images)),
                Entry::Summary { text, .. } => Step::User(vec![Part::Text(format!("The conversation so far was condensed to save space. Continue from these notes.\n\n{text}"))]),
                // A message broken off while the model was still thinking has no text, and some servers refuse that.
                Entry::Assistant { reasoning, text, calls, native, .. } => Step::Assistant { reasoning, text: if text.trim().is_empty() && calls.is_empty() { "(Broken off.)" } else { text }, calls, native: native.as_ref() },
                Entry::Tool { call_id, name, output, images, ok, .. } => Step::Tool { call: call_id, name, ok: *ok, parts: attach(if output.is_empty() { "(no output)".into() } else { output.clone() }, images) },
                Entry::Turn { .. } | Entry::Error { .. } => return None,
            })
        })
        .collect()
}

/// The arguments of a call as the server will accept them.
pub fn valid_args(c: &ToolCall) -> &str {
    if serde_json::from_str::<Value>(&c.args).is_ok_and(|v| v.is_object()) { &c.args } else { "{}" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_messages(system: &str, e: &[Entry], p: Pictures) -> Vec<Value> {
        crate::wire::chat::messages(system, e, p, &crate::models::Model { echo: true, ..Default::default() })
    }
    pub fn user(text: &str) -> Entry {
        Entry::User { id: crate::util::id("u"), ts: 0, text: text.into(), images: vec![], files: vec![], context: String::new(), auto: false, checkpoint: None }
    }
    fn assistant(calls: &[&str]) -> Entry {
        let calls = calls.iter().map(|c| ToolCall { id: c.to_string(), name: "read".into(), args: "{}".into() }).collect();
        Entry::Assistant { id: crate::util::id("a"), ts: 0, reasoning: "because".into(), text: String::new(), calls, usage: Usage::default(), stopped: false, think_ms: 0, native: None }
    }

    #[test]
    fn every_call_gets_an_answer() {
        let mut e = vec![user("hi"), assistant(&["a", "b"])];
        close_open_calls(&mut e);
        let m = to_messages("s", &e, Pictures::InTool);
        assert_eq!(m.len(), 5);
        assert_eq!(m[4]["tool_call_id"], "b");
        close_open_calls(&mut e);
        assert_eq!(e.len(), 4);
    }

    #[test]
    fn reasoning_is_always_sent_back() {
        let m = to_messages("s", &[user("hi"), assistant(&[]), user("more")], Pictures::InTool);
        assert_eq!(m[2]["reasoning_content"], "because");
    }

    #[test]
    fn growing_history_keeps_its_prefix() {
        let mut e = vec![user("one"), assistant(&[])];
        let short = to_messages("s", &e, Pictures::InTool);
        e.push(user("two"));
        let long = to_messages("s", &e, Pictures::InTool);
        assert_eq!(short[..], long[..short.len()]);
    }

    #[test]
    fn a_summary_replaces_what_came_before() {
        let e = vec![user("old"), Entry::Summary { id: "s".into(), ts: 0, text: "notes".into(), kept: vec![] }, user("new")];
        let m = to_messages("sys", &e, Pictures::InTool);
        assert_eq!(m.len(), 3);
        assert!(m[1]["content"].as_str().unwrap().contains("notes"));
    }
}
