//! Does a Firefox window stay usable when another one covers it? Everything happens on the hidden desktop.
//! Usage: covered <firefox.exe> <empty profile folder> <page with a button "Count 0" that counts>
use ghost_screen::*;
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let (fox, other) = (Screen::default(), Screen::default());
    let nap = |s| tokio::time::sleep(std::time::Duration::from_secs(s));
    let w = fox.launch(a[1].clone(), format!("--no-remote --new-instance --profile \"{}\" \"{}\"", a[2], a[3]), true).await?;
    nap(6).await;
    let v = fox.attach(w.id).await?;
    println!("free: {} lines, {}", v.elements.lines().count(), v.title);
    let c = other.launch(a[1].clone(), format!("--no-remote --new-instance --profile \"{}2\" about:blank", a[2]), true).await?;
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let f = win::outer(win::Win(w.id));
        let _ = SetWindowPos(win::Win(c.id).h(), None, f.x - 20, f.y - 20, f.w + 60, f.h + 60, SWP_NOACTIVATE | SWP_NOZORDER);
        println!("fox {:?} cover {:?}", (f.x, f.y, f.w, f.h), { let o = win::outer(win::Win(c.id)); (o.x, o.y, o.w, o.h) });
    }
    nap(6).await;
    let v = fox.act(Act::Look, false).await?;
    println!("covered: {} lines\n{}", v.elements.lines().count(), v.elements.lines().take(60).collect::<Vec<_>>().join("\n"));
    if let Some(n) = v.elements.lines().find(|l| l.contains("button") && l.contains("Count")).and_then(|l| l.split(['[', ']']).nth(1)?.parse().ok()) {
        let v = fox.act(Act::Click { at: Target::Element(n), button: Button::Left, times: 1 }, false).await?;
        println!("click: {}\n{}", v.note, v.elements.lines().filter(|l| l.contains("ount")).collect::<Vec<_>>().join("\n"));
    }
    close_hidden(w.id);
    close_hidden(c.id);
    nap(2).await;
    Ok(())
}
