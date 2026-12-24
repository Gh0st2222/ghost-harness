//! Works out which files a session changed, and which of them hold somebody else's work too.
//!
//! Snapshots cover the whole project, but undo may only take back what this session did.

use crate::checkpoint::Shadow;
use crate::history::FileStat;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// One turn: the states around it and the files that changed in it.
#[derive(Clone, Default, Debug)]
pub struct Touch {
    pub before: Option<String>,
    /// None when the turn never came to its end.
    pub after: Option<String>,
    pub files: Vec<String>,
    pub start: i64,
    pub end: i64,
    /// Why this turn can't be undone.
    pub no_undo: Option<String>,
}

pub struct Other {
    pub title: String,
    pub turns: Vec<Touch>,
}

#[derive(Serialize, Debug)]
pub struct Item {
    #[serde(flatten)]
    pub stat: FileStat,
    /// Set when undoing would also take back work that isn't this session's.
    pub mixed: Option<String>,
}

#[derive(Serialize, Default, Debug)]
pub struct Plan {
    /// The present, but with this session's files as they were before it.
    pub from: String,
    pub now: String,
    pub files: Vec<Item>,
    pub patch: String,
    /// Why some or all changes can't be shown or undone.
    pub why: Option<String>,
    /// Changed files that Ghost has no earlier version of.
    pub lost: Vec<String>,
}

pub const EXPIRED: &str = "the undo data was cleaned up because the session is old";
const OUTSIDE: &str = "Also changed outside this session";
const INTERRUPTED: &str = "Ghost was interrupted here, so this may include your own changes";

struct State {
    base: String,
    mixed: Option<String>,
    touched: i64,
}

/// `only` limits the result to some files, for the view of a single turn.
pub async fn plan(s: &Shadow, turns: &[Touch], only: Option<&HashSet<String>>, others: &[Other]) -> anyhow::Result<Plan> {
    let now = s.take().await?;
    let trees: Vec<String> = turns.iter().flat_map(|t| [&t.before, &t.after]).flatten().cloned().collect::<BTreeSet<_>>().into_iter().collect();
    let gone = s.missing(&trees).await;
    let kept = |t: &Option<String>| t.clone().filter(|t| !gone.contains(t));
    let mut why = turns.iter().rev().find_map(|t| t.no_undo.clone());
    let mut lost = BTreeSet::new();
    let mut state: BTreeMap<String, State> = BTreeMap::new();
    let mut last: Option<String> = None;

    for t in turns {
        let Some(before) = kept(&t.before) else {
            if t.before.is_some() {
                why = Some(EXPIRED.into());
                lost.extend(t.files.iter().cloned());
            }
            continue;
        };
        if let Some(l) = &last {
            gap(s, &mut state, l, &before, others).await?;
        }
        let after = kept(&t.after);
        for f in &t.files {
            let x = state.entry(f.clone()).or_insert_with(|| State { base: before.clone(), mixed: None, touched: 0 });
            x.touched = t.end;
            if after.is_none() {
                x.mixed = Some(INTERRUPTED.into());
            } else if let Some(o) = others.iter().find(|o| o.turns.iter().any(|u| u.start < t.end && u.end > t.start && u.files.contains(f))) {
                x.mixed = Some(also(o));
            }
        }
        last = after.or(last);
    }
    if let Some(l) = &last {
        gap(s, &mut state, l, &now, others).await?;
    }

    state.retain(|p, _| only.is_none_or(|o| o.contains(p)) && !lost.contains(p));
    lost.retain(|p| only.is_none_or(|o| o.contains(p)));
    let mut sides = vec![];
    for (p, x) in &state {
        if let Some(side) = s.differences(&x.base, &now).await?.get(p) {
            sides.push((p.as_str(), side.clone()));
        }
    }
    let from = s.compose(&now, &sides.iter().map(|(p, s)| (*p, s)).collect::<Vec<_>>()).await?;
    let (files, patch) = if from == now { (vec![], String::new()) } else { (s.files(&from, &now).await?, s.patch(&from, &now, None).await?) };
    let files = files.into_iter().map(|stat| Item { mixed: state.get(&stat.path).and_then(|x| x.mixed.clone()), stat }).collect();
    Ok(Plan { from, now, files, patch, why, lost: lost.into_iter().collect() })
}

fn also(o: &Other) -> String {
    format!("Also changed in the session “{}”", o.title)
}

/// Between two turns, everything that changes is somebody else's work.
async fn gap(s: &Shadow, state: &mut BTreeMap<String, State>, end: &str, next: &str, others: &[Other]) -> anyhow::Result<()> {
    let changed = s.differences(end, next).await?;
    let mut reset: HashMap<String, bool> = HashMap::new();
    for (p, x) in state.iter_mut().filter(|(p, _)| changed.contains_key(*p)) {
        // Back to how it was before the session: nothing of the earlier turns is left to undo.
        if !s.differences(&x.base, next).await?.contains_key(p) {
            reset.insert(p.clone(), true);
        } else if x.mixed.is_none() {
            let who = others.iter().find(|o| o.turns.iter().any(|u| u.end > x.touched && u.files.contains(p)));
            x.mixed = Some(who.map_or(OUTSIDE.into(), also));
        }
    }
    state.retain(|p, _| !reset.contains_key(p));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Place {
        s: Shadow,
        work: PathBuf,
        turns: Vec<Touch>,
        clock: i64,
        _t: tempfile::TempDir,
    }

    impl Place {
        fn new(files: &[(&str, &str)]) -> Self {
            let t = tempfile::tempdir().unwrap();
            let work = t.path().join("p");
            std::fs::create_dir(&work).unwrap();
            let p = Self { s: Shadow::at(t.path().join("g"), work.clone()), work, turns: vec![], clock: 0, _t: t };
            files.iter().for_each(|(f, c)| p.put(f, c));
            p
        }
        fn put(&self, f: &str, c: &str) {
            let p = self.work.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, c).unwrap();
        }
        fn get(&self, f: &str) -> Option<String> {
            std::fs::read_to_string(self.work.join(f)).ok()
        }
        async fn turn(&mut self, files: &[(&str, &str)]) -> Touch {
            let before = self.s.take().await.unwrap();
            files.iter().for_each(|(f, c)| self.put(f, c));
            let after = self.s.take().await.unwrap();
            self.clock += 10;
            let t = Touch { files: self.s.differences(&before, &after).await.unwrap().keys().cloned().collect(), before: Some(before), after: Some(after), start: self.clock - 5, end: self.clock, no_undo: None };
            self.turns.push(t.clone());
            t
        }
        async fn plan(&self, others: &[Other]) -> Plan {
            plan(&self.s, &self.turns, None, others).await.unwrap()
        }
    }

    fn names(p: &Plan, mixed: bool) -> Vec<&str> {
        p.files.iter().filter(|f| f.mixed.is_some() == mixed).map(|f| f.stat.path.as_str()).collect()
    }

    #[tokio::test]
    async fn other_work_stays_out_of_the_undo() {
        let mut p = Place::new(&[("a", "a\n"), ("both", "1\n"), ("mine", "m\n")]);
        p.turn(&[("a", "ghost\n"), ("both", "1\nghost\n"), ("sub/new", "n\n")]).await;
        p.put("mine", "my edit\n");
        p.put("fresh", "my file\n");
        p.put("both", "1\nghost\nme\n");
        let plan = p.plan(&[]).await;
        assert_eq!((names(&plan, false), names(&plan, true)), (vec!["a", "sub/new"], vec!["both"]));
        assert!(!plan.patch.contains("my edit") && plan.patch.contains("+ghost"));
        let r = p.s.restore(&plan.from, &plan.now, &["a".into(), "sub/new".into()]).await.unwrap();
        assert_eq!(r.done.len(), 2);
        assert_eq!((p.get("a"), p.get("sub/new")), (Some("a\n".into()), None));
        assert_eq!((p.get("mine").unwrap(), p.get("fresh").unwrap(), p.get("both").unwrap()), ("my edit\n".into(), "my file\n".into(), "1\nghost\nme\n".into()));
    }

    #[tokio::test]
    async fn an_edit_before_ghosts_first_touch_survives() {
        let mut p = Place::new(&[("a", "a\n"), ("b", "b\n")]);
        p.turn(&[("a", "ghost\n")]).await;
        p.put("b", "mine\n");
        p.turn(&[("b", "ghost\n")]).await;
        let plan = p.plan(&[]).await;
        assert_eq!(names(&plan, false), ["a", "b"]);
        p.s.restore(&plan.from, &plan.now, &["a".into(), "b".into()]).await.unwrap();
        assert_eq!((p.get("a").unwrap(), p.get("b").unwrap()), ("a\n".into(), "mine\n".into()));
    }

    #[tokio::test]
    async fn an_edit_between_two_turns_is_noticed() {
        let mut p = Place::new(&[("a", "a\n")]);
        p.turn(&[("a", "ghost\n")]).await;
        p.put("a", "ghost\nme\n");
        p.turn(&[("a", "ghost\nme\nghost\n")]).await;
        assert_eq!(names(&p.plan(&[]).await, true), ["a"]);
        // Once undone, a later turn starts from there and is clean again.
        p.put("a", "a\n");
        p.turn(&[("a", "again\n")]).await;
        assert_eq!(names(&p.plan(&[]).await, false), ["a"]);
    }

    #[tokio::test]
    async fn other_sessions_are_named() {
        let mut p = Place::new(&[("a", "a\n"), ("b", "b\n")]);
        p.turn(&[("a", "one\n"), ("b", "one\n")]).await;
        let later = p.turn(&[("a", "two\n")]).await;
        p.turns.pop();
        let during = Touch { files: vec!["b".into()], start: 4, end: 6, ..Default::default() };
        let plan = p.plan(&[Other { title: "Colours".into(), turns: vec![later] }, Other { title: "Shapes".into(), turns: vec![during] }]).await;
        assert!(plan.files[0].mixed.as_ref().unwrap().contains("Colours") && plan.files[1].mixed.as_ref().unwrap().contains("Shapes"), "{plan:?}");
    }

    #[tokio::test]
    async fn missing_and_interrupted_turns_are_admitted() {
        let mut p = Place::new(&[("a", "a\n"), ("b", "b\n"), ("c", "c\n")]);
        p.turn(&[("a", "g\n")]).await;
        p.turns[0].before = Some("0123456789012345678901234567890123456789".into());
        p.turn(&[("a", "gg\n"), ("b", "g\n")]).await;
        p.turn(&[("c", "g\n")]).await;
        p.turns[2].after = None;
        let plan = p.plan(&[]).await;
        assert_eq!((plan.why.as_deref(), plan.lost.clone()), (Some(EXPIRED), vec!["a".to_string()]));
        assert_eq!((names(&plan, false), names(&plan, true)), (vec!["b"], vec!["c"]));
    }
}
