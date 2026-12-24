//! Runs the syntax check over real code, which should be free of mistakes. Usage: scan <folder>... Prints what it wrongly reports.
use std::collections::BTreeMap;
fn main() {
    let mut n: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut slow = (std::time::Duration::ZERO, String::new());
    for root in std::env::args().skip(1) {
        for e in ignore::WalkBuilder::new(root).standard_filters(false).build().flatten() {
            let ext = e.path().extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if !["js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx", "py", "rs", "go", "java", "cs", "json", "toml", "css", "html", "svelte", "vue"].contains(&ext.as_str()) { continue }
            let Ok(text) = std::fs::read_to_string(e.path()) else { continue };
            let start = std::time::Instant::now();
            let found = ghost_core::check::syntax(e.path(), text.trim_start_matches('\u{feff}'));
            if start.elapsed() > slow.0 { slow = (start.elapsed(), format!("{} ({} KB)", e.path().display(), text.len() / 1024)) }
            let c = n.entry(ext.clone()).or_default();
            c.0 += 1;
            if let Some(p) = found.first() {
                c.1 += 1;
                if c.1 <= 12 { println!("{}:{}: {}\n      {}", e.path().display(), p.line, p.text, p.code) }
            }
        }
    }
    println!("{n:?}\nslowest: {slow:?}");
}
