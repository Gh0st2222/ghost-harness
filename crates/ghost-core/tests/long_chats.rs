//! A long chat keeps only a light form of what was condensed in memory. The log must still have every word, and nothing may be lost by going back.
//! In a process of its own, because the folder of Ghost is set for the whole process.
use ghost_core::history::{self, border, Entry, Meta, Session, ToolCall};
use serde_json::{json, Value};

fn user(n: usize) -> Entry {
    Entry::User { id: format!("msg_{n}"), ts: n as i64, text: format!("Wish {n}"), images: vec![], files: vec![], context: String::new(), auto: false, checkpoint: None }
}
fn step(n: usize) -> [Entry; 2] {
    let (name, args, view) = match n % 3 {
        0 => ("write", json!({"path": format!("part{n}.rs"), "content": format!("fn part{n}() {{}}\n").repeat(200)}), json!({"path": format!("part{n}.rs"), "patch": "+line\n".repeat(300), "added": 300})),
        1 => ("shell", json!({"command": format!("cargo test part{n}; Start-Sleep 20"), "about": format!("Test part {n}")}), json!({"exit": 0})),
        _ => ("plan", json!({"steps": [{"text": format!("Step {n} {}", "with many words ".repeat(40)), "status": "done"}]}), Value::Null),
    };
    [
        Entry::Assistant { id: format!("a{n}"), ts: n as i64, reasoning: format!("I think about {n}. ").repeat(100), text: format!("Said {n}"), calls: vec![ToolCall { id: format!("c{n}"), name: name.into(), args: args.to_string() }], usage: Default::default(), stopped: false, think_ms: 5, native: None },
        Entry::Tool { id: format!("t{n}"), ts: n as i64, call_id: format!("c{n}"), name: name.into(), ok: true, output: format!("The harbour number {n} is open. ").repeat(100), images: vec![], view, ms: 3 },
    ]
}
fn same(a: &[Entry], b: &[Entry]) {
    let text = |l: &[Entry]| l.iter().map(|e| serde_json::to_string(e).unwrap()).collect::<Vec<_>>();
    assert_eq!(a.len(), b.len());
    text(a).iter().zip(text(b)).for_each(|(a, b)| assert!(*a == b, "{}\n{}", &a[..a.len().min(300)], &b[..b.len().min(300)]));
}
fn size(s: &Session) -> usize {
    s.entries.iter().map(|e| serde_json::to_string(e).unwrap().len()).sum()
}

#[test]
fn a_condensed_chat_is_light_and_still_complete() {
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("GHOST_HOME", d.path());
    let mut s = Session::new(Meta { id: "ses_long".into(), title: "Harbour".into(), ..Default::default() }, vec![]);
    let mut all = vec![];
    for n in 0..300 {
        let mut next = vec![];
        if n % 30 == 0 {
            next.push(user(n));
        }
        next.extend(step(n));
        if n % 90 == 89 {
            next.push(Entry::Summary { id: format!("s{n}"), ts: n as i64, text: format!("Notes {n} ").repeat(300), kept: vec![] });
        }
        for e in next {
            all.push(e.clone());
            s.push(e).unwrap();
        }
    }
    let whole: usize = all.iter().map(|e| serde_json::to_string(e).unwrap().len()).sum();
    let at = border(&all);
    for s in [&s, &Session::load("ses_long").unwrap()] {
        assert!(size(s) < whole / 4, "{} of {whole}", size(s));
        // What the model has in front of it is whole, and the rest comes from the log.
        same(&s.entries[at..], &all[at..]);
        same(&s.full(0..all.len()), &all);
        same(&s.full(7..9), &all[7..9]);
        // The overviews still find what they need.
        assert!(matches!(&s.entries[0], Entry::User { text, .. } if text == "Wish 0"));
        assert!(matches!(&s.entries[1], Entry::Assistant { text, calls, reasoning, .. } if text == "Said 0" && calls[0].args.contains("part0.rs") && reasoning.is_empty()));
        assert!(matches!(&s.entries[2], Entry::Tool { view, .. } if view["patch"] == "" && view["path"] == "part0.rs"));
        assert_eq!(ghost_core::hours::of(&s.entries, 0), ghost_core::hours::of(&all, 0));
        assert_eq!(ghost_core::said::wants(&s.entries), ghost_core::said::wants(&all));
        // Every word can be looked up, also those that are only in the log.
        let found = ghost_core::recall::find(s, "harbour number 17");
        assert!(found[0].text.contains("number 17 is open") && found[0].head.contains("plan"), "{} {}", found[0].head, found[0].text);
        assert!(ghost_core::recall::open(s, found[0].at).unwrap().contains("number 17 is open"));
        let (shown, early) = ghost_core::page::newest(s);
        same(&shown, &all[all.len() - shown.len()..]);
        assert_eq!(early.count + shown.len(), all.len());
    }

    // Going back to before it was condensed last: what the model then sees is whole again.
    let mut s = Session::load("ses_long").unwrap();
    let back = all.iter().position(|e| e.id() == "msg_240").unwrap();
    let cut = s.truncate_at("msg_240").unwrap();
    assert_eq!((cut.len(), cut[0].id()), (all.len() - back, "msg_240"));
    assert!(border(&s.entries) < at && border(&s.entries) > 0);
    for s in [&s, &Session::load("ses_long").unwrap()] {
        same(&s.entries[border(&s.entries)..], &all[border(&all[..back])..back]);
        same(&s.full(0..back), &all[..back]);
    }
    // And it goes on from there.
    s.push(user(1000)).unwrap();
    let t = Session::load("ses_long").unwrap();
    same(&t.full(back..back + 1), &[user(1000)]);
    // Before all of it.
    s.truncate_at("msg_30").unwrap();
    same(&s.entries, &all[..all.iter().position(|e| e.id() == "msg_30").unwrap()]);

    // A new session from a part of another one, written at once.
    let mut two = Session::new(Meta { id: "ses_two".into(), ..Default::default() }, all.clone());
    two.save_all().unwrap();
    assert!(size(&two) < whole / 4);
    same(&two.full(0..all.len()), &all);
    same(&Session::load("ses_two").unwrap().full(0..all.len()), &all);
    two.save_all().unwrap();
    same(&two.full(0..all.len()), &all);

    // A crash in the middle of a step: the missing result isn't in the log, and the places of the others still fit.
    let log = history::dir("ses_two").join("log.jsonl");
    let text = std::fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let last = all.len() - 1;
    std::fs::write(&log, lines[..last].join("\n") + "\n{\"type\":\"to").unwrap();
    let mut two = Session::load("ses_two").unwrap();
    assert!(matches!(two.entries.last().unwrap(), Entry::Tool { ok: false, .. }) && two.entries.len() == all.len());
    same(&two.full(0..last), &all[..last]);
    two.push(user(2000)).unwrap();
    two.push(Entry::Summary { id: "end".into(), ts: 9, text: "All".into(), kept: vec![] }).unwrap();
    same(&two.full(0..last), &all[..last]);
    same(&two.full(last + 1..last + 2), &[user(2000)]);
    two.truncate_at("end").unwrap();
    same(&two.full(0..last), &all[..last]);
    same(&Session::load("ses_two").unwrap().full(last + 1..last + 2), &[user(2000)]);
}

/// Loads a real chat and shows how long that takes: GHOST_HOME=<a copy> CHAT=<id> cargo test --release -- --ignored --nocapture a_real_one
#[test]
#[ignore]
fn a_real_one() {
    let id = std::env::var("CHAT").unwrap();
    let t = std::time::Instant::now();
    let s = Session::load(&id).unwrap();
    println!("{} entries in {:?}", s.entries.len(), t.elapsed());
    let t = std::time::Instant::now();
    println!("{} hits in {:?}", ghost_core::recall::find(&s, &std::env::var("FIND").unwrap_or("desktop search".into())).len(), t.elapsed());
}
