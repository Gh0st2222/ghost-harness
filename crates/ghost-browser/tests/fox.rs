//! Drives a real browser of the Firefox family, with throwaway profiles only. Run with
//! `GHOST_TEST_FOX="C:\Program Files\Mozilla Firefox\firefox.exe" cargo test -p ghost-browser --test fox -- --ignored --nocapture`

use ghost_browser::{yours::{Family, Found}, Browser, Live, Spot};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const PAGE: &str = r#"<title>Shop</title><h1>Hello</h1><p id=who></p><p id=store></p>
<button onclick="this.textContent='Clicked '+event.isTrusted">Press me</button>
<input aria-label="Name" value="old"><select aria-label="Size"><option>Small<option>Large</select>
<form onsubmit="event.preventDefault();document.title='Sent '+q.value"><input id=q aria-label="Search"></form>
<button onclick="alert('Careful')">Warn</button><div style="height:3000px"></div><a href="/two">Further</a>
<script>store.textContent='kept: '+localStorage.getItem('k');console.error('a broken thing');fetch('/gone')</script>"#;

fn serve() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut s = s;
                let mut b = [0; 8192];
                let n = s.read(&mut b).unwrap_or(0);
                let q = String::from_utf8_lossy(&b[..n]).to_string();
                let path = q.split(' ').nth(1).unwrap_or("/").to_string();
                let who = if q.contains("login=tester") { "signed in" } else { "signed out" };
                let (code, body, more) = match path.as_str() {
                    "/in" => ("200 OK", "<title>In</title><script>localStorage.setItem('k','yes')</script>in".to_string(), "Set-Cookie: login=tester; Max-Age=86400; Path=/; HttpOnly\r\n"),
                    "/two" => ("200 OK", "<title>Two</title>second page".into(), ""),
                    "/gone" | "/favicon.ico" => ("404 Not Found", String::new(), ""),
                    _ => ("200 OK", PAGE.replace("id=who>", &format!("id=who>{who}")), ""),
                };
                let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            });
        }
    });
    port
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "starts a real browser"]
async fn drives_a_copy_that_is_signed_in() {
    let Ok(exe) = std::env::var("GHOST_TEST_FOX") else { return println!("GHOST_TEST_FOX isn't set.") };
    let root = std::env::temp_dir().join(format!("ghost-fox-{}", std::process::id()));
    let base = format!("http://localhost:{}", serve());
    let fox = |from: &str| Found { id: "fox".into(), name: "Fox".into(), exe: exe.clone().into(), family: Family::Firefox, from: root.join(from), used: None, much: 0 };
    let seen = Arc::new(Mutex::new((0, 0)));
    let s = seen.clone();
    let live: Arc<dyn Fn(Live) + Send + Sync> = Arc::new(move |l| match l {
        Live::Frame { .. } => s.lock().unwrap().0 += 1,
        Live::Cursor { .. } => s.lock().unwrap().1 += 1,
        _ => {}
    });

    // The "user's" browser signs in and stays open.
    let user = Browser::new(root.join("user"), live.clone());
    user.be(Some(fox("nothing"))).await;
    user.open("u", &format!("{base}/in")).await.unwrap();
    assert!(user.trouble().is_none(), "{:?}", user.trouble());
    tokio::time::sleep(std::time::Duration::from_secs(7)).await;

    let b = Browser::new(root.join("agent"), live);
    b.be(Some(fox("user-fox"))).await;
    let t = Instant::now();
    let v = b.open("a", &base).await.unwrap();
    println!("first page after {:?}\n{}\n-- {}", t.elapsed(), v.text, v.note);
    assert!(b.trouble().is_none(), "{:?}", b.trouble());
    println!("signed in: {} / storage: {}", v.text.contains("signed in"), v.text.contains("kept: yes"));
    assert_eq!(v.title, "Shop");
    assert!(v.jpeg.as_ref().is_some_and(|j| j.starts_with(&[0xff, 0xd8])), "the picture is a JPEG");
    let n = |text: &str, what: &str| Spot::Ref(text.lines().find(|l| l.contains(what)).and_then(|l| l.trim_start_matches('[').split(']').next()?.parse().ok()).unwrap_or_else(|| panic!("no {what}")));

    let t = Instant::now();
    let w = b.click("a", n(&v.text, "Press me"), "left", 1).await.unwrap();
    println!("click {:?}", t.elapsed());
    assert!(w.text.contains("Clicked true"), "{}", w.text);
    let w = b.type_text("a", Some(n(&w.text, "\"Name\"")), "Zoë — ok", true, false).await.unwrap();
    assert!(w.text.contains("= \"Zoë — ok\""), "{}", w.text);
    let w = b.type_text("a", Some(n(&w.text, "\"Size\"")), "large", false, false).await.unwrap();
    assert!(w.text.contains("= \"Large\""), "{}", w.text);
    let w = b.type_text("a", Some(n(&w.text, "\"Search\"")), "cats", false, true).await.unwrap();
    assert_eq!(w.title, "Sent cats");
    let w = b.click("a", n(&w.text, "\"Warn\""), "left", 1).await.unwrap();
    assert!(w.note.contains("Careful"), "{}", w.note);
    let w = b.scroll("a", None, 0.0, 5.0).await.unwrap();
    println!("scrolled: {}", w.note);
    assert!(!w.note.contains(" 0-"), "{}", w.note);
    assert_eq!(b.eval("a", "await new Promise(r=>setTimeout(()=>r({a:[1,2],b:null}),5))").await.unwrap().replace([' ', '\n'], ""), r#"{"a":[1,2],"b":null}"#);
    assert_eq!(b.eval("a", "const z=1;z+1").await.unwrap(), "2");
    assert_eq!(b.eval("a", "const z=2;z+1").await.unwrap(), "3");
    assert_eq!(b.eval("a", "const y = await Promise.resolve(4); y * 2").await.unwrap(), "8");
    assert!(b.eval("a", "nothing.here").await.unwrap_err().to_string().contains("nothing"));
    let c = b.console("a").await.unwrap();
    println!("console: {c}");
    assert!(c.contains("a broken thing") && c.contains("404"));
    let w = b.resize("a", 390, 844, None).await.unwrap();
    println!("resized: {}", w.note);
    assert_eq!(b.eval("a", "innerWidth").await.unwrap(), "390");
    let full = b.look("a", true).await.unwrap().jpeg.unwrap();
    println!("whole page {} bytes", full.len());
    let w = b.open("a", &format!("{base}/two")).await.unwrap();
    assert_eq!(w.title, "Two");
    assert!(b.history("a", true).await.unwrap().text.contains("Hello"));
    assert!(b.open("a", "http://localhost:1/").await.is_err());
    b.user_input("a", &serde_json::json!({"kind": "wheel", "x": 50, "y": 50, "dy": 200})).await.unwrap();
    b.open("other", &base).await.unwrap();
    b.close_tab("other").await;
    println!("frames and cursors: {:?}", seen.lock().unwrap());
    assert!(seen.lock().unwrap().0 > 5 && seen.lock().unwrap().1 > 3);

    // Signing out in the copy and starting again must not undo the user's side, and the other way round.
    b.close().await;
    user.open("u", &format!("{base}/in")).await.unwrap();
    let t = Instant::now();
    let v2 = b.open("a", &base).await.unwrap();
    println!("second start {:?}", t.elapsed());
    b.close().await;
    user.close().await;
    let _ = std::fs::remove_dir_all(&root);
    assert!(v.text.contains("signed in") && v.text.contains("kept: yes"), "the copy isn't signed in");
    assert!(v2.text.contains("signed in"));
}
