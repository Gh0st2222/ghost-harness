//! Drives throwaway windows in the background and checks that the person's pointer and focus never move.
//! Usage: live <target.exe> <log file> <picture folder> [edge.exe page.html]. With HIDDEN=1 it all happens on the hidden desktop.
use ghost_screen::*;
use std::time::Instant;

fn pointer() -> (i32, i32) {
    let mut p = Default::default();
    unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p); }
    (p.x, p.y)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let log = || std::fs::read_to_string(&a[2]).unwrap_or_default();
    let _ = std::fs::remove_file(&a[2]);
    let hidden = std::env::var_os("HIDDEN").is_some();
    let s = Screen::default();
    let front = win::foreground();
    // Samples the desktop focus and the pointer all the time, not only at the end.
    let ours = std::sync::Arc::new(std::sync::Mutex::new((Vec::<isize>::new(), 0u32, 0u32)));
    let seen = ours.clone();
    let begun = Instant::now();
    std::thread::spawn(watch_mouse);
    let (mut last, mut run) = (0, 0);
    std::thread::spawn(move || loop {
        let (f, p, idle) = (win::foreground().0, pointer(), win::idle_ms());
        std::thread::sleep(std::time::Duration::from_millis(4));
        let mut o = seen.lock().unwrap();
        run = if o.0.contains(&f) { run + 1 } else { 0 };
        o.1 = o.1.max(run);
        if std::env::var_os("TRACE").is_some() && win::idle_ms() < idle { println!("  [{:?}] system input seen, pointer {:?} -> {:?}", begun.elapsed(), p, pointer()); }
        if std::env::var_os("TRACE").is_some() && f != last { last = f; println!("  [{:?}] front: {} '{}'", begun.elapsed(), win::exe(win::thread_pid(win::Win(f)).1), if o.0.contains(&f) { win::title(win::Win(f)) } else { "(not ours)".into() }); }
        o.2 = SIMULATED.load(std::sync::atomic::Ordering::SeqCst);
    });
    let mut bad = 0;
    let mut tick = Instant::now();
    let mut check = |name: &str, ok: bool| {
        println!("{} {name}  ({:.1}s)", if ok { "ok  " } else { "FAIL" }, tick.elapsed().as_secs_f32());
        tick = Instant::now();
        bad += !ok as i32;
    };

    let t = s.launch(a[1].clone(), format!("\"{}\"", a[2]), hidden).await?;
    let cover = s.launch(a[1].clone(), format!("\"{}.cover\" cover", a[2]), hidden).await?;
    ours.lock().unwrap().0 = vec![t.id, cover.id];
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let _ = SetWindowPos(win::Win(t.id).h(), Some(win::Win(cover.id).h()), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    if hidden {
        let there: Vec<isize> = hidden_windows().iter().map(|w| w.id).collect();
        check("on the hidden desktop only", there.contains(&t.id) && there.contains(&cover.id) && all_windows().iter().all(|w| w.id != t.id && w.id != cover.id));
        check("a picture without holding it", hidden_frame(t.id, 900_000.0, 0).is_ok_and(|(n, j)| j.is_some_and(|j| j.len() > 3000) && n > 0));
    }
    let find = |v: &View, what: &str| -> Target { Target::Element(v.elements.lines().find(|l| l.contains(what)).and_then(|l| l.split(['[', ']']).nth(1)?.parse().ok()).unwrap_or(999)) };
    let only_web = std::env::var_os("ONLY_WEB").is_some();
    if !only_web {
    let v = s.attach(t.id).await?;
    println!("  user idle at start: {}ms", win::idle_ms());
    std::fs::write(format!("{}/target.jpg", a[3]), &v.jpeg)?;
    for _ in 0..2 {
        let c = Instant::now(); let shot = capture::shoot(win::Win(t.id))?; let a = c.elapsed();
        let c = Instant::now(); let _ = win::family(win::Win(t.id)); let b = c.elapsed();
        let c = Instant::now(); let j = capture::jpeg(&shot.image, 82); println!("     capture {a:?} (of which finding windows {b:?}), jpeg {:?} for {} KB", c.elapsed(), j.len() / 1024);
        let c = Instant::now(); s.act(Act::Look, false).await?; println!("     look {:?}", c.elapsed());
    }
    let clock = Instant::now();

    let v = s.act(Act::Click { at: find(&v, "\"Apply\""), button: Button::Left, times: 1 }, false).await?;
    check("button", log().contains("apply"));
    let v = s.act(Act::Click { at: find(&v, "\"Enabled\""), button: Button::Left, times: 1 }, false).await?;
    check("checkbox", log().contains("check=True"));
    let _ = s.act(Act::Type { at: Some(find(&v, "field \"Name\"")), text: "Zoë & co".into() }, false).await?;
    check("typing", log().contains("text=Zoë & co"));
    let v = s.act(Act::Key { keys: "ctrl+a backspace".into() }, false).await?;
    check("ctrl+a, backspace", log().trim_end().ends_with("text="));
    let _ = s.act(Act::Set { at: find(&v, "field \"Name\""), text: "replaced".into() }, false).await?;
    check("set value", log().contains("text=replaced"));
    let v = s.act(Act::Key { keys: "ctrl+s".into() }, false).await?;
    check("ctrl+s shortcut", log().contains("save"));
    println!("     note: {}", v.note);
    let v = s.act(Act::Click { at: find(&v, "dropdown"), button: Button::Left, times: 1 }, false).await?;
    check("dropdown lists its options", v.note.contains("Small | Large"));
    let v = s.act(Act::Set { at: find(&v, "dropdown"), text: "large".into() }, false).await?;
    check("dropdown by text", log().contains("size=Large"));
    let _ = v;
    s.act(Act::Drag { from: Target::Point(80, 300), to: Target::Point(420, 370) }, false).await?;
    check("drag", log().contains("down Left") && log().contains("moves=True"));
    let v = s.act(Act::Click { at: Target::Point(300, 330), button: Button::Right, times: 1 }, false).await?;
    check("right click", log().contains("down Right"));
    std::fs::write(format!("{}/after.jpg", a[3]), &v.jpeg)?;
    println!("     nine actions took {:.1}s", clock.elapsed().as_secs_f32());

    }
    if a.len() > 5 {
        let w = s.launch(a[4].clone(), format!("--app=\"file:///{}\" --user-data-dir=\"{}\\edge-{}\" --no-first-run --disable-sync --allow-browser-signin=false --disable-features=msImplicitSignin --window-size=900,600", a[5].replace('\\', "/"), a[3], std::process::id()), hidden).await?;
        ours.lock().unwrap().0.push(w.id);
        let mut v = s.attach(w.id).await?;
        for _ in 0..6 {
            if v.elements.contains("Place order") { break; }
            v = s.act(Act::Wait { ms: 500 }, false).await?;
        }
        println!("{}", v.elements);
        let v = s.act(Act::Type { at: Some(find(&v, "field \"Name\"")), text: "Ana".into() }, false).await?;
        println!("     type: {}", v.note);
        let v = s.act(Act::Click { at: find(&v, "\"Place order\""), button: Button::Left, times: 1 }, false).await?;
        println!("     title: {} / {}", v.title, v.note);
        check("Chromium field and button", v.title.contains("Ana|Small"));
        let v = s.act(Act::Scroll { at: None, dx: 0, dy: 10 }, false).await?;
        println!("     scroll: {} / {}", v.note, v.elements.lines().filter(|l| l.contains("Far button") || l.contains("Place order")).collect::<Vec<_>>().join(" "));
        check("Chromium scroll", !v.note.contains("Nothing visible"));
        std::fs::write(format!("{}/edge.jpg", a[3]), &v.jpeg)?;
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(win::Win(w.id).h()), windows::Win32::UI::WindowsAndMessaging::WM_CLOSE, Default::default(), Default::default()); }
    }

    println!("pointer now {:?}, idle for {}ms", pointer(), win::idle_ms());
    let (_, focus, moved) = ours.lock().unwrap().clone();
    println!("longest time without focus: {focus} samples of about 5 ms, pointer moved in {moved}; the user is in {:?}", win::foreground() == front);
    check("the user's focus never left for longer than a blink", focus < 12);
    check("the user's pointer was never moved", moved == 0);
    let hidden = list(|_| false);
    check("titles of other windows stay hidden", !hidden.is_empty() && hidden.iter().all(|(w, _)| w.title.is_empty()));
    s.release().await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    for w in [t.id, cover.id] {
        unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(win::Win(w).h()), windows::Win32::UI::WindowsAndMessaging::WM_CLOSE, Default::default(), Default::default()); }
    }
    println!("{} problems", bad);
    Ok(())
}

/// Simulated mouse events that reached the desktop. The user's own movements carry no such mark.
static SIMULATED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn watch_mouse() {
    use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
    unsafe extern "system" fn see(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code >= 0 && (*(l.0 as *const MSLLHOOKSTRUCT)).flags & LLMHF_INJECTED != 0 { SIMULATED.fetch_add(1, std::sync::atomic::Ordering::SeqCst); }
        CallNextHookEx(None, code, w, l)
    }
    unsafe {
        let _hook = SetWindowsHookExW(WH_MOUSE_LL, Some(see), None, 0);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
    }
}
