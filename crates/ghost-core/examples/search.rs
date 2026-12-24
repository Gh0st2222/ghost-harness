//! Tries the web search with real questions.
//! cargo run -p ghost-core --example search -- [kind] "a question"     shows what the model gets
//! cargo run -p ghost-core --example search -- check                   asks questions with known answers
//! cargo run -p ghost-core --example search -- hard                    the same with rare and awkward ones

use ghost_core::search::{Question, Search};
use std::time::{Duration, Instant};

/// Kind, question, and words of which one has to be in the passages.
const KNOWN: &[(&str, &str, &[&str])] = &[
    ("code", "IMAGE_REL_BASED_DIR64 value and meaning base relocation", &["10"]),
    ("code", "tokio select recv cancel safe", &["cancel safe", "cancellation safe"]),
    ("code", "\"cannot borrow\" \"as mutable more than once at a time\" E0499", &["E0499"]),
    ("web", "FreeBSD linuxulator how syscalls are translated", &["sysent", "syscall"]),
    ("packages", "rust crate parse PE files goblin object pelite", &["pelite", "goblin"]),
    ("packages", "svelte markdown renderer npm", &["svelte"]),
    ("web", "WCAG 2.2 minimum contrast ratio normal text", &["4.5"]),
    ("papers", "attention is all you need transformer", &["Transformer"]),
    ("code", "PowerShell Start-Process RedirectStandardOutput wait", &["RedirectStandardOutput"]),
    ("code", "css grid-template-areas example", &["grid-template-areas"]),
];

/// Rare facts, long questions, exact messages and things that changed lately.
const HARD: &[(&str, &str, &[&str])] = &[
    ("code", "what happens to a rust future dropped in the middle of tokio AsyncReadExt read_exact, is it cancel safe", &["not cancellation safe", "not cancel safe"]),
    ("code", "x86_64 SWAPGS when is it needed interrupt from user mode IDT entry", &["GS"]),
    ("code", "\"LNK2019\" unresolved external symbol __imp_ rust windows-sys link", &["LNK2019"]),
    ("code", "NtCreateUserProcess PS_ATTRIBUTE_LIST minimal parameters", &["PS_ATTRIBUTE", "RtlCreateProcessParameters"]),
    ("web", "how many base relocation blocks does a PE file need per page and what is the block size field", &["4K", "4 KB", "4096", "4KB"]),
    ("web", "latest stable Rust version release notes", &["1.9"]),
    ("packages", "tauri 2 plugin global shortcut", &["global-shortcut"]),
    ("web", "UEFI ExitBootServices returns EFI_INVALID_PARAMETER memory map key", &["map key", "MapKey", "memory map"]),
    ("news", "rust language", &["Rust"]),
    ("web", "wie funktioniert virtueller Speicher Seitentabelle x86", &["Seitentabelle"]),
    ("code", "svelte 5 $effect runs infinitely effect_update_depth_exceeded", &["effect_update_depth_exceeded"]),
    ("web", "opentype font variable axis wght range valid values", &["1000"]),
];

fn question(kind: &str, query: &str) -> Question {
    Question { query: query.into(), kind: kind.into(), ..Default::default() }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let s = Search::default();
    if let Some(set) = args.first().and_then(|a| match a.as_str() { "check" => Some(KNOWN), "hard" => Some(HARD), _ => None }) {
        let mut right = 0;
        for (kind, q, any) in set {
            let t = Instant::now();
            match s.ask(&question(kind, q), None).await {
                Ok(f) => {
                    let body = f.text.split("## Also found").next().unwrap_or("");
                    let ok = any.iter().any(|w| body.contains(w));
                    right += ok as usize;
                    println!("{} {:4.1}s {:5} characters, {} read  {kind}: {q}\n     {}", if ok { "ok  " } else { "MISS" }, t.elapsed().as_secs_f32(), f.text.len(), f.read, f.text.lines().next().unwrap_or("").split(" What follows").next().unwrap_or(""));
                    for r in f.results.iter().take(6) {
                        println!("     {} {}", if r["read"] == true { "+" } else { "-" }, r["url"].as_str().unwrap_or(""));
                    }
                }
                Err(e) => println!("MISS {kind}: {q}\n     {e}"),
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        println!("{right} of {}", set.len());
        return;
    }
    let (kind, q) = match args.as_slice() {
        [q] => ("web", q),
        [k, q] => (k.as_str(), q),
        _ => return println!("search [kind] \"question\", or: search check"),
    };
    let t = Instant::now();
    println!("{}", s.ask(&question(kind, q), None).await.map_or_else(|e| e, |f| f.text));
    println!("\n{:.1}s", t.elapsed().as_secs_f32());
}
