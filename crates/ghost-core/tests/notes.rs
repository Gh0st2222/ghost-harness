//! The agent's working notes. In a process of its own, because the folder of Ghost is set for the whole process.
use ghost_core::{instructions::memory_file, notes};
use serde_json::json;
use std::path::Path;

#[test]
fn notes_come_change_and_go() {
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("GHOST_HOME", d.path());
    let p = Path::new("C:\\clock");
    let do_ = |v| notes::change(p, &v);
    let file = |about: Option<&Path>| std::fs::read_to_string(memory_file(about)).unwrap_or_default();
    assert!(notes::section(p).is_empty() && notes::state(p) == 0 && notes::current("Be good", "") && !notes::current("# Your working notes about x", ""));

    // One about the user, from the user, and one about the project, from the work.
    let (_, first) = do_(json!({"action": "add", "note": "Never use the user's mouse for tests", "why": "they work on this computer", "about": "user", "from": "user"})).unwrap();
    assert!(file(None).starts_with("- Never use the user's mouse for tests. Why: they work on this computer. (the user said so, 20"));
    let (say, _) = do_(json!({"note": "The build takes\n40 seconds.", "why": "it looks stuck before"})).unwrap();
    assert!(say.contains("one note about this project") && file(Some(p)).starts_with("- The build takes 40 seconds. Why: it looks stuck before. (found while working"));
    let (section, state) = (notes::section(p), notes::state(p));
    assert!(section.contains("mouse for tests") && section.contains("40 seconds") && section.contains("not rules") && notes::current(&format!("Be good\n{section}"), &section));
    assert!(do_(json!({"note": "x"})).unwrap_err().contains("`why` is missing"));
    assert!(do_(json!({"note": "Never use the user's mouse for tests", "why": "again"})).unwrap_err().contains("already"));

    // Changing and removing, by a few words, wherever the note is.
    let (_, v) = do_(json!({"action": "change", "old": "40 SECONDS", "note": "The build takes 90 seconds", "why": "it grew"})).unwrap();
    assert!(v["theirs"] == false && file(Some(p)).contains("90 seconds") && !file(Some(p)).contains("40 seconds") && notes::state(p) != state);
    notes::undo(p, &v).unwrap();
    assert!(file(Some(p)).contains("40 seconds") && notes::state(p) == state && notes::undo(p, &v).is_err());
    assert!(do_(json!({"action": "remove", "old": "why", "why": "x"})).unwrap_err().contains("Several"));
    assert!(do_(json!({"action": "remove", "old": "harbour", "why": "x"})).unwrap_err().contains("No note contains"));
    let (_, v) = do_(json!({"action": "remove", "old": "mouse", "why": "they said it's fine now"})).unwrap();
    assert!(v["theirs"] == true && file(None).is_empty());
    notes::undo(p, &v).unwrap();
    assert!(file(None).contains("mouse") && notes::undo(p, &v).is_err());
    notes::undo(p, &first).unwrap();
    assert!(file(None).is_empty());

    // Lines the user wrote, and a full list.
    std::fs::write(memory_file(None), "# Mine\n\nI like green\n").unwrap();
    assert!(do_(json!({"action": "change", "old": "green", "note": "They like blue", "why": "they said so"})).unwrap().1["theirs"] == true);
    assert!(file(None).starts_with("# Mine\n\n- They like blue."));
    let words = ["tide", "moon", "sun", "wind", "rope", "sail"];
    for i in 0..29 {
        do_(json!({"note": format!("{} {} {i} {}", words[i % 6], words[i / 6], i * 7), "why": "w"})).unwrap();
    }
    assert!(do_(json!({"note": "Something else entirely", "why": "w"})).unwrap_err().contains("full, with 30 notes"));
}
