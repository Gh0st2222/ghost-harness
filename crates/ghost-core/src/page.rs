//! The part of a long chat the interface shows. Tens of thousands of steps at once make a window slow and large.

use crate::history::{Entry, Session};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

/// About so many entries are shown first, and come with each look further back.
pub const SOME: usize = 400;
/// How much more is taken to begin where a turn begins.
const MORE: usize = 400;
const PICTURES: usize = 30;
const SAID: usize = 100;

/// Where a part that ends before `end` begins: with a turn if one is near, but never between a call and its result.
fn start(all: &[Entry], end: usize) -> usize {
    let want = end.saturating_sub(SOME);
    let begins = |i: usize| i == 0 || matches!(all[i], Entry::User { auto: false, .. }) || matches!(all[i - 1], Entry::Turn { .. });
    (want.saturating_sub(MORE)..=want).rev().find(|i| begins(*i)).or_else(|| (0..=want).rev().find(|i| *i == 0 || matches!(all[*i], Entry::Assistant { .. } | Entry::Summary { .. }))).unwrap_or(0)
}

/// What the side pane and the message box still need from the part that isn't shown.
#[derive(Serialize, Default, Debug)]
pub struct Earlier {
    /// How many entries there are.
    pub count: usize,
    /// Every file that was changed.
    pub files: BTreeSet<String>,
    /// The last turn that changed any.
    pub turn: Option<String>,
    /// The newest pictures, oldest first: the call and its result, or the user's message.
    pub pictures: Vec<Value>,
    /// The user's messages, oldest first: the entry and its text.
    pub said: Vec<(String, String)>,
}

fn earlier(all: &[Entry]) -> Earlier {
    let mut out = Earlier { count: all.len(), ..Default::default() };
    for (i, e) in all.iter().enumerate().rev() {
        match e {
            Entry::Turn { id, files, .. } if !files.is_empty() => {
                out.turn.get_or_insert_with(|| id.clone());
                out.files.extend(files.iter().map(|f| f.path.clone()));
            }
            Entry::User { id, text, images, auto, .. } => {
                if !auto && out.said.len() < SAID {
                    out.said.push((id.clone(), text.clone()));
                }
                if !images.is_empty() && out.pictures.len() < PICTURES {
                    out.pictures.push(serde_json::json!({"entry": e}));
                }
            }
            Entry::Tool { call_id, images, .. } if !images.is_empty() && out.pictures.len() < PICTURES => {
                let call = all[..i].iter().rev().find_map(|e| if let Entry::Assistant { calls, .. } = e { Some(calls.iter().find(|c| c.id == *call_id)) } else { None }).flatten();
                let mut e = e.clone();
                if let Entry::Tool { output, .. } = &mut e {
                    output.clear();
                }
                out.pictures.push(serde_json::json!({"entry": e, "call": call}));
            }
            _ => {}
        }
    }
    out.pictures.reverse();
    out.said.reverse();
    out
}

/// The newest part, and what matters of the rest.
pub fn newest(s: &Session) -> (Vec<Entry>, Earlier) {
    let at = start(&s.entries, s.entries.len());
    part(s, at, s.entries.len())
}

/// The part before an entry. With `to`, everything back to that entry.
pub fn before(s: &Session, id: &str, to: Option<&str>) -> (Vec<Entry>, Earlier) {
    let all = &s.entries;
    let end = all.iter().position(|e| e.id() == id).unwrap_or(0);
    let mut at = start(all, end);
    if let Some(to) = to.and_then(|to| all[..end].iter().position(|e| e.id() == to)) {
        at = at.min(to);
    }
    part(s, at, end)
}

fn part(s: &Session, at: usize, end: usize) -> (Vec<Entry>, Earlier) {
    (s.full(at..end).iter().map(Entry::plain).collect(), earlier(&s.entries[..at]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn chat(steps: usize, turn: usize) -> Vec<Entry> {
        let mut out = vec![];
        for i in 0..steps {
            if i % turn == 0 {
                out.push(serde_json::from_value(json!({"type": "user", "id": format!("u{i}"), "ts": i, "text": format!("wish {i}")})).unwrap());
            }
            out.push(serde_json::from_value(json!({"type": "assistant", "id": format!("a{i}"), "ts": i, "reasoning": "", "text": "", "calls": [{"id": format!("c{i}"), "name": "read", "args": "{}"}]})).unwrap());
            out.push(serde_json::from_value(json!({"type": "tool", "id": format!("t{i}"), "ts": i, "call_id": format!("c{i}"), "name": "read", "ok": true, "output": "long text", "images": if i % 10 == 0 { vec![format!("{i}.png")] } else { vec![] }})).unwrap());
            if i % turn == turn - 1 {
                out.push(serde_json::from_value(json!({"type": "turn", "id": format!("e{i}"), "ts": i, "ms": 1, "files": [{"path": format!("{}.txt", i % 7), "added": 1, "removed": 0, "kind": "added"}]})).unwrap());
            }
        }
        out
    }

    #[test]
    fn the_parts_make_the_whole_again() {
        for (steps, turn) in [(3, 2), (900, 5), (900, 5000), (1000, 330)] {
            let s = Session::new(Default::default(), chat(steps, turn));
            let all = &s.entries;
            let (mut got, mut early) = newest(&s);
            assert!(got.len() <= SOME + MORE + 3);
            while early.count > 0 {
                // A result without its call can't be shown.
                assert!(!matches!(got[0], Entry::Tool { .. } | Entry::Turn { .. }), "{steps} {turn}");
                let (more, next) = before(&s, got[0].id(), None);
                assert!(!more.is_empty() && more.len() <= SOME + MORE + 3 && next.count + more.len() == early.count);
                got.splice(0..0, more);
                early = next;
            }
            assert_eq!(got.iter().map(Entry::id).collect::<Vec<_>>(), all.iter().map(Entry::id).collect::<Vec<_>>());
        }
    }

    #[test]
    fn the_rest_is_still_known() {
        let s = Session::new(Default::default(), chat(900, 5));
        let all = &s.entries;
        let (shown, early) = newest(&s);
        assert!(matches!(&shown[0], Entry::User { .. }));
        assert_eq!((early.files.len(), early.pictures.len(), early.said.len()), (7, PICTURES, SAID));
        assert_eq!(early.count + shown.len(), all.len());
        assert!(early.turn.is_some_and(|t| t.starts_with('e')));
        let p = early.pictures.last().unwrap();
        assert!(p["call"]["id"] == p["entry"]["call_id"] && p["entry"]["output"] == "" && early.said.last().unwrap().0.starts_with('u'));
        let (back, early) = before(&s, shown[0].id(), Some("u10"));
        assert!(back[0].id() == "u10" && early.said.last().unwrap().0 == "u5");
        assert_eq!(before(&s, "gone", None).0.len(), 0);
    }
}
