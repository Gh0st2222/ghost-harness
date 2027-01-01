//! Chats after a crash or a power cut. In a process of its own, because the folder of Ghost is set for the whole process.
use ghost_core::history::{self, Entry, Meta, Session};
use std::path::Path;

fn user(n: usize) -> Entry {
    Entry::User { id: format!("msg_{n}"), ts: 1000 + n as i64, text: format!("Wish number {n}"), images: vec![], files: vec![], context: if n == 1 { "Date: today\nProject folder: C:\\Clock".into() } else { String::new() }, auto: false, checkpoint: None }
}
fn texts(id: &str) -> Vec<String> {
    let s = Session::load(id).unwrap();
    s.entries.iter().filter_map(|e| if let Entry::User { text, .. } = e { Some(text.clone()) } else { None }).collect()
}
fn chat(id: &str) -> Session {
    let mut s = Session::new(Meta { id: id.into(), title: "Clock".into(), project: "C:\\Clock".into(), pinned: true, ..Default::default() }, vec![]);
    (1..=3).for_each(|n| s.push(user(n)).unwrap());
    s
}
fn write(p: &Path, f: impl FnOnce(Vec<u8>) -> Vec<u8>) {
    let old = std::fs::read(p).unwrap();
    std::fs::write(p, f(old)).unwrap();
}

#[test]
fn only_what_is_damaged_is_lost() {
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("GHOST_HOME", d.path());
    let all = ["Wish number 1", "Wish number 2", "Wish number 3"];
    let file = |id: &str, name: &str| history::dir(id).join(name);
    let known = |id: &str| history::list().into_iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id} isn't in the list"));

    // The file about the session came out empty, or full of zeros.
    for (id, broken) in [("ses_empty", vec![]), ("ses_zero", vec![0u8; 900]), ("ses_half", b"{\"id\":\"ses_half\",\"ti".to_vec())] {
        chat(id);
        write(&file(id, "meta.json"), |_| broken);
        assert!(known(id).pinned && known(id).title == "Clock", "{id}");
        assert_eq!(texts(id), all, "{id}");
        // It goes on as if nothing had happened.
        let mut s = Session::load(id).unwrap();
        s.push(user(4)).unwrap();
        assert_eq!((texts(id).len(), known(id).project), (4, "C:\\Clock".into()), "{id}");
    }

    // Not even the safe copy is left: the log still tells what it was about.
    chat("ses_log");
    std::fs::remove_file(file("ses_log", "meta.safe.json")).unwrap();
    std::fs::write(file("ses_log", "meta.json"), "").unwrap();
    let m = known("ses_log");
    assert_eq!((m.title.as_str(), m.project.as_str(), m.created, m.updated), ("Wish number 1", "C:\\Clock", 1001, 1003));
    assert_eq!(texts("ses_log"), all);

    // One bad letter costs one message, not the whole chat.
    chat("ses_byte");
    write(&file("ses_byte", "log.jsonl"), |mut b| {
        let at = b.windows(8).position(|w| w == b"number 2").unwrap();
        b[at] = 0xff;
        b
    });
    assert_eq!(texts("ses_byte").len(), 2);
    assert!(history::search("number 3").iter().any(|(id, _)| id == "ses_byte"));

    // Zeros or half a line at the end. What comes next has a line of its own.
    for (id, tail) in [("ses_tail", vec![0u8; 300]), ("ses_cut", b"{\"type\":\"user\",\"id\":\"msg_9\",\"te".to_vec())] {
        chat(id);
        write(&file(id, "log.jsonl"), |b| [b, tail].concat());
        assert_eq!(texts(id), all, "{id}");
        let mut s = Session::load(id).unwrap();
        s.push(user(4)).unwrap();
        s.push(user(5)).unwrap();
        assert_eq!(texts(id).len(), 5, "{id}");
    }

    // A folder without a chat is none.
    std::fs::create_dir_all(history::dir("ses_nothing")).unwrap();
    assert!(Session::load("ses_nothing").is_err() && history::list().iter().all(|m| m.id != "ses_nothing"));
}
