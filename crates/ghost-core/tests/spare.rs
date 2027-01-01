//! The second copy. In a process of its own, because the folder of Ghost is set for the whole process.
use ghost_core::spare::{self, Job};
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git").args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "core.autocrlf=false"]).args(args).current_dir(dir).output().unwrap();
    assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().into()
}
fn put(p: PathBuf, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}
fn read(p: PathBuf) -> String {
    std::fs::read_to_string(&p).unwrap_or_else(|_| panic!("{} is missing", p.display()))
}

#[test]
fn everything_can_be_had_again() {
    let d = tempfile::tempdir().unwrap();
    let (home, p, out) = (d.path().join("home"), d.path().join("Clock é"), d.path().join("other drive"));
    std::env::set_var("GHOST_HOME", &home);
    std::fs::create_dir_all(&out).unwrap();
    put(home.join("sessions/ses_1/log.jsonl"), "one\n");
    put(home.join("sessions/ses_2/log.jsonl"), "two\n");
    put(home.join("memory.md"), "- a note\n");
    put(home.join("memory/clock.md"), "- another\n");
    put(home.join("settings.json"), "{}");
    put(p.join("src/main.rs"), "fn main() {}\r\n");
    put(p.join(".gitignore"), "secret.env\n");
    put(p.join("secret.env"), "x");
    put(p.join("target/big.bin"), "x");
    git(&p, &["init", "-q", "-b", "main"]);
    let job = |id: &str| Job { folder: out.clone(), id: id.into(), projects: vec![p.clone()] };
    // Before the first commit there are only files.
    spare::copy(&job("me")).unwrap();
    let root = out.join("Ghost copy");
    let here = std::fs::read_dir(root.join("projects")).unwrap().next().unwrap().unwrap().path();
    assert!(here.file_name().unwrap().to_string_lossy().starts_with("Clock é ") && !here.join("history.git").exists());

    git(&p, &["add", "-A"]);
    git(&p, &["commit", "-q", "-m", "First"]);
    git(&p, &["branch", "idea"]);
    git(&p, &["tag", "v1"]);
    put(p.join("notes/new.txt"), "not committed yet\n");
    let before = git(&p, &["for-each-ref"]);
    spare::copy(&job("me")).unwrap();
    let files = here.join("files");
    assert_eq!(read(files.join("src/main.rs")), "fn main() {}\r\n");
    assert_eq!(read(files.join("notes/new.txt")), "not committed yet\n");
    assert!(!files.join("secret.env").exists() && !files.join("target").exists() && !files.join(".git").exists());
    assert_eq!((read(root.join("chats/ses_1/log.jsonl")), read(root.join("notes/memory.md")), read(root.join("notes/memory/clock.md"))), ("one\n".into(), "- a note\n".into(), "- another\n".into()));
    assert!(!root.join("notes/settings.json").exists() && root.join("How to get things back.txt").exists());
    // The original repository is as it was.
    assert_eq!(git(&p, &["for-each-ref"]), before);
    assert!(git(&p, &["remote"]).is_empty());

    // A chat that grew only gets its new lines. One that was cut back and written on is copied whole.
    let (chat, copy) = (home.join("sessions/ses_1/log.jsonl"), root.join("chats/ses_1/log.jsonl"));
    for text in ["one\ntwo\n", "one\ntwo\nthree\n", "one\nTWO\nfour\nfive\n", "one\n"] {
        put(chat.clone(), text);
        spare::copy(&job("me")).unwrap();
        assert_eq!(read(copy.clone()), text);
        assert!(copy.metadata().unwrap().modified().unwrap().duration_since(chat.metadata().unwrap().modified().unwrap()).unwrap_or_default().as_secs() < 2);
    }

    // Later: a new commit, a changed, a removed and a read-only file.
    put(p.join("src/main.rs"), "fn main() { ring() }\n");
    std::fs::remove_dir_all(p.join("notes")).unwrap();
    git(&p, &["commit", "-q", "-a", "-m", "Ring"]);
    let mut ro = files.join(".gitignore").metadata().unwrap().permissions();
    ro.set_readonly(true);
    std::fs::set_permissions(files.join(".gitignore"), ro).unwrap();
    put(p.join(".gitignore"), "secret.env\n*.log\n");
    spare::copy(&job("me")).unwrap();
    assert_eq!(read(files.join("src/main.rs")), "fn main() { ring() }\n");
    assert!(!files.join("notes").exists() && read(files.join(".gitignore")).contains("*.log"));
    // As the user would do it.
    git(d.path(), &["clone", "-q", &here.join("history.git").to_string_lossy(), "back"]);
    let back = d.path().join("back");
    assert_eq!(git(&back, &["log", "--format=%s"]), "Ring\nFirst");
    assert!(git(&back, &["branch", "-a"]).contains("origin/idea") && git(&back, &["tag"]) == "v1");
    assert_eq!(git(&back, &["rev-parse", "HEAD"]), git(&p, &["rev-parse", "HEAD"]));

    // A chat that is gone here stays there, unless the user deleted it.
    std::fs::remove_dir_all(home.join("sessions/ses_1")).unwrap();
    spare::copy(&job("me")).unwrap();
    assert!(root.join("chats/ses_1/log.jsonl").exists());
    spare::forget(&out.to_string_lossy(), "me", "ses_1");
    spare::forget(&out.to_string_lossy(), "me", "..");
    assert!(!root.join("chats/ses_1").exists() && root.join("chats/ses_2").exists());

    // Another installation, such as after a broken disk, leaves the old copy alone.
    std::fs::remove_file(home.join("memory.md")).unwrap();
    put(home.join("memory.md"), "- fresh\n");
    spare::copy(&job("new me")).unwrap();
    assert_eq!((read(root.join("notes/memory.md")), read(out.join("Ghost copy 2/notes/memory.md"))), ("- a note\n".into(), "- fresh\n".into()));
    let s = spare::state(&out.to_string_lossy(), "new me", &["C:\\Work\\Clock".into()]);
    assert!(s.at > 0 && s.place.ends_with("Ghost copy 2") && s.same_disk.contains(&String::new()));
    assert_eq!(spare::state("", "me", &[]), Default::default());

    // What can't work says why, and the rest is copied all the same.
    let gone = Job { folder: d.path().join("unplugged"), id: "me".into(), projects: vec![] };
    assert!(spare::copy(&gone).unwrap_err().to_string().contains("Is the drive connected?") && !gone.folder.exists());
    put(home.join("sessions/ses_3/log.jsonl"), "three\n");
    let e = spare::copy(&Job { projects: vec![d.path().join("nowhere"), p.clone()], ..job("me") }).unwrap_err().to_string();
    assert!(e.contains("nowhere: the folder is gone") && root.join("chats/ses_3").exists(), "{e}");
    std::fs::create_dir_all(p.join("inside")).unwrap();
    assert!(spare::copy(&Job { folder: p.join("inside"), ..job("me") }).unwrap_err().to_string().contains("inside the project"));
}
