#![windows_subsystem = "windows"]
//! Ghost's engine for a window that is another program.
//!
//! In: `{"id": 1, "call": "boot", "args": {}}`. Out: `{"id": 1, "ok": …}` or `{"id": 1, "error": "…"}`, and `{"event": "ghost", "data": …}` in between.
//! A line with `"bytes": n` is followed by n raw bytes, the pixels of a picture. When the input ends, the program ends.

use base64::{engine::general_purpose::STANDARD, Engine as _};
use ghost_core::engine::{Event, Kind};
use ghost_core::{util, Engine};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::time::Duration;

pub mod tauri;
pub mod tauri_plugin_opener;
mod system;

// Today's window doesn't use all of what it gets here, and this one doesn't use all of its functions.
#[allow(dead_code, unused_imports)]
mod commands {
    include!(concat!(env!("OUT_DIR"), "/commands.rs"));
}
#[allow(dead_code, unused_imports)]
mod notice {
    include!(concat!(env!("OUT_DIR"), "/notice.rs"));
}
#[allow(dead_code, unused_imports)]
mod terminal {
    include!(concat!(env!("OUT_DIR"), "/terminal.rs"));
}
#[allow(dead_code, unused_imports)]
mod update {
    include!(concat!(env!("OUT_DIR"), "/update.rs"));
}

use tauri::{AppHandle, Emitter, Inner, Manager};

pub struct App {
    pub engine: Arc<Engine>,
    pub terminals: terminal::Terminals,
    pub files: commands::FileCache,
    pub notices: notice::Notices,
    pub updates: update::Updates,
    pub stop_key: AtomicBool,
}

/// One argument of a call. What isn't there counts as null, which is fine where it may be left out.
pub fn arg<T: serde::de::DeserializeOwned>(a: &Value, name: &str) -> Result<T, String> {
    serde_json::from_value(a[name].clone()).map_err(|e| format!("\"{name}\" isn't right: {e}"))
}
pub fn out<T: serde::Serialize>(r: Result<T, String>) -> Result<Value, String> {
    r.and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
}

/// Everything goes out through one thread, so lines never mix.
#[derive(Clone)]
pub struct Out(mpsc::Sender<(Value, Vec<u8>)>, Arc<AtomicUsize>);
impl Out {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel::<(Value, Vec<u8>)>();
        let frames = Arc::new(AtomicUsize::new(0));
        let left = frames.clone();
        std::thread::spawn(move || {
            let mut o = std::io::BufWriter::with_capacity(1 << 16, std::io::stdout().lock());
            let mut next = rx.recv();
            while let Ok((mut v, bytes)) = next {
                let frame = v["event"] == "frame";
                if !bytes.is_empty() {
                    v["bytes"] = json!(bytes.len());
                }
                let sent = serde_json::to_writer(&mut o, &v).map_err(std::io::Error::from).and_then(|_| o.write_all(b"\n")).and_then(|_| o.write_all(&bytes));
                if frame {
                    left.fetch_sub(1, Ordering::Relaxed);
                }
                if sent.is_err() {
                    return;
                }
                next = match rx.try_recv() {
                    Ok(x) => Ok(x),
                    Err(_) => {
                        if o.flush().is_err() {
                            return;
                        }
                        rx.recv()
                    }
                };
            }
        });
        Out(tx, frames)
    }
    pub fn event(&self, name: &str, data: Value) {
        let _ = self.0.send((json!({"event": name, "data": data}), vec![]));
    }
    fn answer(&self, id: &Value, r: Result<(Value, Vec<u8>), String>) {
        let _ = self.0.send(match r {
            Ok((v, b)) => (json!({"id": id, "ok": v}), b),
            Err(e) => (json!({"id": id, "error": e}), vec![]),
        });
    }
    /// A live picture. When the window is behind, this one is left out, since a newer one comes anyway.
    fn frame(&self, mut about: Value, base64: &str, most: u32) {
        if self.1.load(Ordering::Relaxed) > 1 {
            return;
        }
        let Some(img) = STANDARD.decode(base64).ok().and_then(|b| image::load_from_memory(&b).ok()) else { return };
        let (w, h, px) = pixels(img, most, most);
        (about["iw"], about["ih"]) = (json!(w), json!(h));
        self.1.fetch_add(1, Ordering::Relaxed);
        let _ = self.0.send((json!({"event": "frame", "data": about}), px));
    }
}

fn pixels(img: image::DynamicImage, w: u32, h: u32) -> (u32, u32, Vec<u8>) {
    let img = if img.width() > w || img.height() > h { img.resize(w.max(1), h.max(1), image::imageops::FilterType::Triangle) } else { img };
    (img.width(), img.height(), img.into_rgba8().into_raw())
}

/// A picture as plain pixels: from a `data:` address or a file, not larger than asked for.
fn picture(a: &Value) -> Result<(Value, Vec<u8>), String> {
    let src = a["src"].as_str().unwrap_or("");
    let bytes = match src.split_once(";base64,") {
        Some((_, b)) => STANDARD.decode(b).map_err(|e| e.to_string())?,
        None => std::fs::read(src).map_err(|e| e.to_string())?,
    };
    let img = image::load_from_memory(&bytes).map_err(|_| "This kind of picture can't be shown here.".to_string())?;
    let (full_w, full_h) = (img.width(), img.height());
    let most = |k: &str| a[k].as_u64().unwrap_or(2000).clamp(1, 4000) as u32;
    let (w, h, px) = pixels(img, most("w"), most("h"));
    Ok((json!({"w": w, "h": h, "full_w": full_w, "full_h": full_h}), px))
}

fn prefs() -> std::path::PathBuf {
    util::home().join("window.json")
}

/// Written beside the old file first, so a crash never leaves half of it.
fn keep_prefs(v: &Value) -> std::io::Result<()> {
    let new = prefs().with_extension("new");
    std::fs::write(&new, v.to_string())?;
    std::fs::rename(new, prefs())
}

/// What only this window needs. Everything else are the functions of today's window.
async fn own(h: &AppHandle, name: &str, a: &Value) -> Option<Result<(Value, Vec<u8>), String>> {
    let plain = |v: Value| Some(Ok((v, vec![])));
    let b = a.clone();
    let wait = |e: tokio::task::JoinError| e.to_string();
    match name {
        "picture" => Some(tokio::task::spawn_blocking(move || picture(&b)).await.unwrap_or_else(|e| Err(wait(e)))),
        "choose" => {
            let s = move |k: &str| b[k].as_str().unwrap_or("").to_string();
            Some(tokio::task::spawn_blocking(move || json!(system::choose(&s("what"), &s("title"), &s("name")))).await.map(|v| (v, vec![])).map_err(wait))
        }
        "copied_picture" => plain(tokio::task::spawn_blocking(system::copied).await.ok().flatten().map(|p| json!(format!("data:image/png;base64,{}", STANDARD.encode(p)))).unwrap_or(Value::Null)),
        "prefs" => plain(std::fs::read(prefs()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}))),
        "save_prefs" => Some(keep_prefs(&a["prefs"]).map(|_| (Value::Null, vec![])).map_err(|e| e.to_string())),
        // The window says when it is looked at, because only it is told.
        "focused" => {
            let app = h.state::<App>();
            app.notices.clear();
            app.engine.unseen.store(system::minimized(), Ordering::Relaxed);
            plain(Value::Null)
        }
        "busy" => {
            let e = &h.state::<App>().engine;
            plain(json!({"running": e.running(), "jobs": e.jobs()}))
        }
        _ => None,
    }
}

/// Live pictures go out as pixels. Everything else goes out as it is.
fn tell(h: &AppHandle, e: &Event) {
    let v = serde_json::to_value(e).unwrap_or_default();
    let out = h.0.out.clone();
    match (v["kind"].as_str(), v["live"]["type"].as_str()) {
        (Some("screen_frame"), _) => tokio::task::spawn_blocking(move || out.frame(json!({"of": "screen", "session": v["session"]}), v["data"].as_str().unwrap_or(""), 1400)).is_finished(),
        (Some("browser"), Some("frame")) => tokio::task::spawn_blocking(move || out.frame(json!({"of": "page", "session": v["session"], "width": v["live"]["width"], "height": v["live"]["height"]}), v["live"]["data"].as_str().unwrap_or(""), 1400)).is_finished(),
        _ => return out.event("ghost", v),
    };
}

#[tokio::main]
async fn main() {
    let h = AppHandle(Arc::new(Inner { app: OnceLock::new(), out: Out::new() }));
    let (hh, rt) = (h.clone(), tokio::runtime::Handle::current());
    let engine = Engine::new(Arc::new(move |e: Event| {
        let _in = rt.enter();
        tell(&hh, &e);
        if matches!(e.kind, Kind::Ask { .. } | Kind::Answered { .. } | Kind::Started | Kind::Ended { .. } | Kind::Standing { .. }) {
            // Reads the session, so it must not run inside the engine's own call.
            tokio::spawn(notice::tell(hh.clone(), e));
        }
    }));
    let stop = engine.clone();
    let ours = std::env::var_os("GHOST_QUIET").is_some() || system::stop_key(move || stop.stop_all());
    let _ = h.0.app.set(App { engine: engine.clone(), terminals: Default::default(), files: Default::default(), notices: Default::default(), updates: Default::default(), stop_key: AtomicBool::new(ours) });
    // After an update, the work goes on where it stopped for it.
    engine.resume_paused();
    engine.upload_all();
    let e = engine.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(90)).await;
        loop {
            e.clean_undo().await;
            tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
    tokio::spawn(update::keep_looking(h.clone()));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines() {
            let Ok(l) = l else { break };
            if let Ok(v) = serde_json::from_str::<Value>(&l) {
                let _ = tx.send(v);
            }
        }
    });
    let _ = h.emit("ready", Value::Null);
    while let Some(mut v) = rx.recv().await {
        let (h, id, name, args) = (h.clone(), v["id"].take(), v["call"].as_str().unwrap_or("").to_string(), v["args"].take());
        // Keys have to reach a terminal in the order they were pressed.
        let in_order = name == "write_term" || name == "browser_input";
        let work = async move {
            let r = match own(&h, &name, &args).await {
                Some(r) => r,
                None => commands::call(h.clone(), &name, args).await.map(|v| (v, vec![])),
            };
            h.0.out.answer(&id, r);
        };
        if in_order { work.await } else { drop(tokio::spawn(work)) }
    }
    let app = h.state::<App>();
    app.terminals.close_all();
    app.notices.clear();
    app.engine.shutdown().await;
}
