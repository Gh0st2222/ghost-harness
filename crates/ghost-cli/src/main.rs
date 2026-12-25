//! Ghost in a terminal: `ghost "fix the failing test"`. Runs one request in the current folder and prints what happens.

use ghost_core::config::Mode;
use ghost_core::engine::{Answer, Kind};
use ghost_core::{Engine, Entry};
use std::io::Write;

const HELP: &str = "\
Usage: ghost [options] \"what to do\"

  --mode plan|ask|auto|full   how much Ghost may do alone (default: auto)
  --copy                      work in a separate copy of the project, on its own branch
  --yes                       approve what it asks for, for unattended use
  --session ID                continue an earlier session
  --json                      print every event as one JSON line
  --model SERVICE:MODEL       use this model, such as anthropic:claude-opus-5-6 or ollama:qwen3:8b
  --key [SERVICE]             save an API key, read from standard input (default: OpenCode Go)";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (mut mode, mut yes, mut json, mut copy, mut session, mut model, mut words) = (None, false, false, false, None, None, vec![]);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--mode" => mode = Some(match args.next().as_deref() { Some("plan") => Mode::Plan, Some("ask") => Mode::Ask, Some("full") => Mode::Full, _ => Mode::Auto }),
            "--yes" => yes = true,
            "--copy" => copy = true,
            "--json" => json = true,
            "--session" => session = args.next(),
            "--model" => model = args.next(),
            "--key" => {
                let mut k = String::new();
                std::io::stdin().read_line(&mut k)?;
                let id = args.next().unwrap_or("go".into());
                let mut s = ghost_core::Settings::load();
                let Some(service) = s.service(&id) else { anyhow::bail!("There is no service called {id}. These are known: {}", ghost_core::services::known().map(|s| s.id).collect::<Vec<_>>().join(", ")) };
                s.set_key(&service, &k)?;
                if !s.connected.contains(&id) {
                    s.connected.push(id);
                    s.save()?;
                }
                println!("Saved for {}.", service.name);
                return Ok(());
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ => words.push(a),
        }
    }
    if words.is_empty() {
        println!("{HELP}");
        return Ok(());
    }
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let engine = Engine::new(std::sync::Arc::new(move |e| { let _ = tx.send(e); }));
    engine.refresh_models().await;
    let live = match session {
        Some(s) => engine.open(&s)?,
        None if copy => engine.create_copy(&std::env::current_dir()?, mode, &words.join(" ")).await?,
        None => engine.create(&std::env::current_dir()?, mode)?,
    };
    if let Some(m) = model {
        let m = engine.settings().full(&m);
        engine.change_meta(&live.id, |meta| meta.model = m)?;
    }
    engine.send(&live.id, words.join(" "), vec![])?;
    let mut ok = true;
    while let Some(e) = rx.recv().await {
        if json {
            println!("{}", serde_json::to_string(&e)?);
        }
        match e.kind {
            Kind::Text { text } if !json => {
                print!("{text}");
                std::io::stdout().flush()?;
            }
            Kind::Running { name, args, .. } if !json => println!("\n  > {name} {}", args["about"].as_str().or(args["path"].as_str()).or(args["pattern"].as_str()).or(args["action"].as_str()).unwrap_or("")),
            Kind::Clear { notice } if !json && !notice.is_empty() => println!("\n  ! {notice}"),
            Kind::Entry { entry: Entry::Error { text, .. } } if !json => println!("\nError: {text}"),
            Kind::Entry { entry: Entry::Tool { ok: false, output, .. } } if !json => println!("    failed: {}", output.lines().next().unwrap_or("")),
            Kind::Ask { ask } => {
                let mut a = Answer { allow: yes && ask.kind != "question", ..Default::default() };
                if !yes && !json {
                    println!("\n? {} ({})\n  {}\n  [y]es, or say why not:", ask.title, ask.reason, ask.detail);
                    let mut s = String::new();
                    std::io::stdin().read_line(&mut s)?;
                    let s = s.trim().to_string();
                    a.allow = ask.kind == "question" && !s.is_empty() || s.eq_ignore_ascii_case("y") || s.eq_ignore_ascii_case("yes");
                    a.note = s;
                }
                engine.answer(&live.id, &ask.id, a)?;
            }
            Kind::Ended { ok: o } => {
                ok = o;
                break;
            }
            _ => {}
        }
    }
    let m = &engine.snapshot(&live.id)?["meta"];
    if let (false, Some(c)) = (json, m["copy"].as_object()) {
        println!("\n\nThe work is in {}, on the branch {}.", c["root"].as_str().unwrap_or(""), c["branch"].as_str().unwrap_or(""));
    }
    if !json {
        println!("\n\n({}, about ${:.4}. Continue with --session {})", m["title"].as_str().unwrap_or(""), m["total"]["cost"].as_f64().unwrap_or(0.0), live.id);
    }
    engine.shutdown().await;
    std::process::exit(!ok as i32);
}
