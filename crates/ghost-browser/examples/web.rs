//! Usage: live <profile folder> <page.html> <picture folder>
use ghost_browser::*;
use std::sync::{atomic::{AtomicU32, Ordering}, Arc};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let frames = Arc::new(AtomicU32::new(0));
    let f = frames.clone();
    let b = Browser::new(a[1].clone().into(), Arc::new(move |l| { if matches!(l, Live::Frame { .. }) { f.fetch_add(1, Ordering::Relaxed); } }));
    let t = std::time::Instant::now();
    let v = b.open("one", &a[2]).await?;
    println!("opened in {:?}\n{}\nnote: {}", t.elapsed(), v.text, v.note);
    let find = |v: &View, w: &str| Spot::Ref(v.text.lines().find(|l| l.starts_with('[') && l.contains(w)).and_then(|l| l[1..].split(']').next()?.parse().ok()).unwrap_or(999));
    let t = std::time::Instant::now();
    let v = b.type_text("one", Some(find(&v, "Name")), "Ana é", true, false).await?;
    let v = b.type_text("one", Some(find(&v, "Size")), "large", false, false).await?;
    let v = b.click("one", find(&v, "Gift"), "left", 1).await?;
    let v = b.click("one", find(&v, "Place order"), "left", 1).await?;
    let mut bad = 0;
    let mut check = |n: &str, ok: bool| { println!("{} {n}", if ok { "ok  " } else { "FAIL" }); bad += !ok as i32; };
    check("form", v.title.contains("Ana é|Large|true|trusted=true"));
    let v = b.click("one", find(&v, "In shadow"), "left", 1).await?;
    check("shadow content", v.title == "shadow ok");
    let v = b.click("one", find(&v, "Far button"), "left", 1).await?;
    check("scrolls to a far button", v.title.ends_with("low"));
    println!("     six actions took {:?}", t.elapsed());
    check("console", b.console("one").await?.contains("a warning"));
    check("eval", b.eval("one", "1+1").await? == "2");
    let v = b.resize("one", 390, 800, Some(true)).await?;
    std::fs::write(format!("{}/phone.jpg", a[3]), v.jpeg.unwrap())?;
    std::fs::write(format!("{}/full.jpg", a[3]), b.look("one", true).await?.jpeg.unwrap())?;
    check("missing file is an error", b.open("two", "C:\\nope\\x.html").await.is_err());
    check("live frames", frames.load(Ordering::Relaxed) > 3);
    b.close().await;
    println!("{bad} problems");
    Ok(())
}
