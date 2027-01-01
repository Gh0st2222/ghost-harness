//! The agent's own browser: an ordinary Edge or Chrome with a separate profile, driven over the DevTools protocol.
//! It normally has no window, so nothing appears on the user's desktop. When the user wants it, it is a second copy of the
//! browser they use themselves.

mod bidi;
pub mod yours;

use anyhow::{anyhow, bail, ensure, Context};
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use yours::{Family, Found};
use tokio_tungstenite::tungstenite::Message;

const PAGE: &str = include_str!("page.js");
const WIDTH: u32 = 1280;
const HEIGHT: u32 = 820;

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Live {
    /// A base64 JPEG of the page for the live view.
    Frame { tab: String, data: String, width: u32, height: u32 },
    Cursor { tab: String, x: f64, y: f64, press: bool },
    Page { tab: String, url: String, title: String },
}
type OnLive = Arc<dyn Fn(Live) + Send + Sync>;

#[derive(Default)]
struct TabState {
    console: Vec<String>,
    failed: Vec<String>,
    dialogs: Vec<String>,
    loads: u64,
    busy: HashMap<String, Instant>,
    size: (u32, u32),
    /// Until when the live view asks for pictures by itself.
    follow: Option<Instant>,
}

struct Conn {
    out: mpsc::UnboundedSender<Message>,
    waiting: Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>,
    next: AtomicU64,
    /// DevTools session to tab state.
    tabs: Mutex<HashMap<String, Arc<Mutex<TabState>>>>,
    names: Mutex<HashMap<String, String>>,
    /// Set for a browser that speaks BiDi.
    live: Option<OnLive>,
}

struct Running {
    conn: Arc<Conn>,
    child: tokio::process::Child,
    #[cfg(windows)]
    _job: Option<job::Job>,
}

#[cfg(windows)]
mod job {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::*;
    /// The browser must not outlive the app, even after a crash.
    pub struct Job(HANDLE);
    unsafe impl Send for Job {}
    impl Job {
        pub fn holding(process: std::os::windows::io::RawHandle) -> Option<Self> {
            unsafe {
                let job = CreateJobObjectW(None, None).ok()?;
                let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as _, std::mem::size_of_val(&info) as u32).ok()?;
                AssignProcessToJobObject(job, HANDLE(process)).ok()?;
                Some(Self(job))
            }
        }
    }
    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

pub struct Browser {
    profile: PathBuf,
    run: tokio::sync::Mutex<Option<Running>>,
    /// Owner (an agent session) to DevTools session.
    tabs: Mutex<HashMap<String, String>>,
    live: OnLive,
    visible: Mutex<bool>,
    /// The browser to be a copy of. None means a plain one.
    yours: Mutex<Option<Found>>,
    /// What went wrong with that copy, so the plain one is used.
    trouble: Mutex<Option<String>>,
}

pub struct View {
    pub title: String,
    pub url: String,
    pub text: String,
    pub jpeg: Option<Vec<u8>>,
    pub note: String,
}

fn find_browser() -> Option<PathBuf> {
    let vars = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"];
    let paths = ["Microsoft\\Edge\\Application\\msedge.exe", "Google\\Chrome\\Application\\chrome.exe", "BraveSoftware\\Brave-Browser\\Application\\brave.exe"];
    paths.iter().flat_map(|p| vars.iter().filter_map(move |v| Some(PathBuf::from(std::env::var_os(v)?).join(p)))).find(|p| p.is_file())
}

impl Browser {
    pub fn new(profile: PathBuf, live: OnLive) -> Self {
        Self { profile, run: Default::default(), tabs: Default::default(), live, visible: Mutex::new(false), yours: Mutex::new(None), trouble: Mutex::new(None) }
    }

    /// The same as `be`, before anything was started.
    pub fn start_as(&self, yours: Found) {
        *self.yours.lock().unwrap() = Some(yours);
    }

    /// Chooses what the agent's browser is a copy of. Takes effect when it starts the next time, which is soon if that changes something.
    pub async fn be(&self, yours: Option<Found>) {
        let same = {
            let mut now = self.yours.lock().unwrap();
            let same = now.as_ref().map(|f| &f.id) == yours.as_ref().map(|f| &f.id);
            *now = yours;
            same
        };
        if !same {
            *self.trouble.lock().unwrap() = None;
            self.close().await;
        }
    }

    /// The browser this is a copy of, while it is one.
    pub fn yours(&self) -> Option<Found> {
        self.yours.lock().unwrap().clone().filter(|_| self.trouble().is_none())
    }

    /// Whether this session has a page open already.
    pub fn has_tab(&self, owner: &str) -> bool {
        self.tabs.lock().unwrap().contains_key(owner)
    }

    pub fn trouble(&self) -> Option<String> {
        self.trouble.lock().unwrap().clone()
    }

    /// Edge was the browser of earlier versions, so its profile keeps the old name.
    fn folder(&self, yours: Option<&Found>) -> PathBuf {
        match yours {
            Some(f) if f.id != "edge" => self.profile.with_file_name(format!("{}-{}", self.profile.file_name().unwrap_or_default().to_string_lossy(), f.id)),
            _ => self.profile.clone(),
        }
    }

    async fn conn(&self) -> anyhow::Result<Arc<Conn>> {
        let mut run = self.run.lock().await;
        if let Some(r) = run.as_mut() {
            if r.child.try_wait()?.is_none() && !r.conn.out.is_closed() {
                return Ok(r.conn.clone());
            }
            *run = None;
            self.tabs.lock().unwrap().clear();
        }
        let yours = self.yours();
        let started = match &yours {
            Some(f) if f.family == Family::Firefox => self.start_fox(f).await,
            _ => self.start_chrome(yours.as_ref()).await,
        };
        let r = match started {
            Ok(r) => r,
            Err(e) => {
                let Some(f) = yours else { return Err(e) };
                *self.trouble.lock().unwrap() = Some(format!("{} didn't start: {e}", f.name));
                self.start_chrome(None).await?
            }
        };
        // Files only reach the disk when the user asked for them, and that goes through the shell tool.
        let _ = r.conn.call(None, "Browser.setDownloadBehavior", json!({"behavior": "deny"})).await;
        let conn = r.conn.clone();
        *run = Some(r);
        Ok(conn)
    }

    async fn start_chrome(&self, yours: Option<&Found>) -> anyhow::Result<Running> {
        let exe = yours.map(|f| f.exe.clone()).or_else(find_browser).ok_or_else(|| anyhow!("No Edge, Chrome or Brave found on this computer."))?;
        let profile = self.folder(yours);
        std::fs::create_dir_all(&profile)?;
        let port_file = profile.join("DevToolsActivePort");
        let _ = std::fs::remove_file(&port_file);
        let mut cmd = tokio::process::Command::new(exe);
        cmd.arg(format!("--user-data-dir={}", profile.display()))
            .args(["--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--disable-sync", "--allow-browser-signin=false", "--disable-background-timer-throttling", "--disable-renderer-backgrounding"])
            .args(["--disable-features=msEdgeSidebarV2,msHubApps,Translate,msImplicitSignin", "--allow-file-access-from-files", "--force-device-scale-factor=1"])
            .arg(format!("--window-size={WIDTH},{HEIGHT}"));
        if !*self.visible.lock().unwrap() {
            cmd.args(["--headless=new", "--hide-scrollbars", "--mute-audio"]);
        }
        cmd.arg("about:blank");
        self.start(cmd, 25, move || {
            let t = std::fs::read_to_string(&port_file).ok()?;
            let mut l = t.lines();
            Some(format!("ws://127.0.0.1:{}{}", l.next()?, l.next()?))
        }, false).await
    }

    async fn start_fox(&self, f: &Found) -> anyhow::Result<Running> {
        let profile = self.folder(Some(f));
        let (from, to) = (f.from.clone(), profile.clone());
        tokio::task::spawn_blocking(move || yours::prepare(&from, &to)).await??;
        let port_file = profile.join("WebDriverBiDiServer.json");
        let _ = std::fs::remove_file(&port_file);
        let mut cmd = tokio::process::Command::new(&f.exe);
        cmd.args(["--no-remote", "--new-instance", "--profile"]).arg(&profile).args(["--remote-debugging-port", "0"]).arg("--width").arg(WIDTH.to_string()).arg("--height").arg((HEIGHT + 90).to_string());
        if !*self.visible.lock().unwrap() {
            cmd.arg("--headless");
        }
        cmd.env("MOZ_CRASHREPORTER_DISABLE", "1");
        let r = self.start(cmd, 30, move || {
            let v: Value = serde_json::from_str(&std::fs::read_to_string(&port_file).ok()?).ok()?;
            Some(format!("ws://127.0.0.1:{}/session", v["ws_port"].as_u64()?))
        }, true).await?;
        r.conn.send(None, "session.new", json!({"capabilities": {"alwaysMatch": {"unhandledPromptBehavior": {"default": "ignore"}}}})).await?;
        r.conn.send(None, "session.subscribe", json!({"events": bidi::EVENTS})).await?;
        Ok(r)
    }

    /// Starts the program, waits until it says where it listens, and connects.
    async fn start(&self, mut cmd: tokio::process::Command, limit: u64, address: impl Fn() -> Option<String>, fox: bool) -> anyhow::Result<Running> {
        cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true);
        let mut child = cmd.spawn()?;
        #[cfg(windows)]
        let _job = child.raw_handle().and_then(job::Job::holding);
        let config = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default().max_message_size(None).max_frame_size(None);
        let start = Instant::now();
        let (ws, _) = loop {
            if let Some(url) = address() {
                // The address can be there a moment before anybody listens.
                match tokio_tungstenite::connect_async_with_config(url, Some(config), true).await {
                    Ok(c) => break c,
                    Err(e) if start.elapsed().as_secs() >= limit => return Err(e.into()),
                    Err(_) => {}
                }
            }
            ensure!(start.elapsed().as_secs() < limit && child.try_wait()?.is_none(), "The browser didn't start.");
            tokio::time::sleep(Duration::from_millis(40)).await;
        };
        let (mut sink, mut source) = ws.split();
        let (out, mut rx) = mpsc::unbounded_channel::<Message>();
        tokio::spawn(async move {
            while let Some(m) = rx.recv().await {
                if sink.send(m).await.is_err() {
                    break;
                }
            }
        });
        let conn = Arc::new(Conn { out, waiting: Default::default(), next: AtomicU64::new(1), tabs: Default::default(), names: Default::default(), live: fox.then(|| self.live.clone()) });
        let (weak, live) = (Arc::downgrade(&conn), self.live.clone());
        tokio::spawn(async move {
            while let Some(Ok(m)) = source.next().await {
                let (Some(c), Ok(text)) = (weak.upgrade(), m.into_text()) else { continue };
                if let Ok(v) = serde_json::from_str::<Value>(&text) {
                    c.receive(v, &live);
                }
            }
            if let Some(c) = weak.upgrade() {
                c.waiting.lock().unwrap().clear();
            }
        });
        Ok(Running {
            conn,
            child,
            #[cfg(windows)]
            _job,
        })
    }

    async fn tab(&self, owner: &str) -> anyhow::Result<Tab> {
        let conn = self.conn().await?;
        let known = self.tabs.lock().unwrap().get(owner).cloned();
        let sid = match known {
            Some(s) => s,
            None => {
                let t = conn.call(None, "Target.createTarget", json!({"url": "about:blank"})).await?;
                let a = conn.call(None, "Target.attachToTarget", json!({"targetId": t["targetId"], "flatten": true})).await?;
                let sid = a["sessionId"].as_str().context("no session")?.to_string();
                conn.tabs.lock().unwrap().insert(sid.clone(), Arc::new(Mutex::new(TabState { size: (WIDTH, HEIGHT), ..Default::default() })));
                conn.names.lock().unwrap().insert(sid.clone(), owner.into());
                self.tabs.lock().unwrap().insert(owner.into(), sid.clone());
                for m in ["Page.enable", "Runtime.enable", "Network.enable", "Log.enable"] {
                    conn.call(Some(&sid), m, json!({})).await?;
                }
                // A window's own frame takes some height, so set the page size itself.
                conn.call(Some(&sid), "Emulation.setDeviceMetricsOverride", json!({"width": WIDTH, "height": HEIGHT, "deviceScaleFactor": 1, "mobile": false})).await.ok();
                conn.call(Some(&sid), "Page.startScreencast", json!({"format": "jpeg", "quality": 62, "maxWidth": 1280, "maxHeight": 1000})).await.ok();
                conn.call(Some(&sid), "Emulation.setFocusEmulationEnabled", json!({"enabled": true})).await.ok();
                sid
            }
        };
        let state = conn.tabs.lock().unwrap().get(&sid).cloned().context("The tab is gone.")?;
        Ok(Tab { conn, sid, state, owner: owner.into(), live: self.live.clone() })
    }

    pub async fn open(&self, owner: &str, url: &str) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        let url = url.trim();
        let url = if url.contains("://") || url.starts_with("about:") || url.starts_with("data:") {
            url.to_string()
        } else if url.len() > 2 && url.as_bytes()[1] == b':' {
            format!("file:///{}", url.replace('\\', "/").replace(' ', "%20"))
        } else if url.starts_with("localhost") || url.starts_with("127.0.0.1") {
            format!("http://{url}")
        } else {
            format!("https://{url}")
        };
        {
            let mut s = t.state.lock().unwrap();
            s.console.clear();
            s.failed.clear();
            s.busy.clear();
        }
        let r = t.call("Page.navigate", json!({"url": url})).await?;
        if let Some(e) = r["errorText"].as_str().filter(|e| *e != "net::ERR_ABORTED") {
            bail!("The page didn't open: {e}");
        }
        t.settle(true).await;
        t.view("", true).await
    }

    pub async fn look(&self, owner: &str, full: bool) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        t.settle(false).await;
        let mut v = t.view("", !full).await?;
        if full {
            v.jpeg = Some(t.full_page().await?);
        }
        Ok(v)
    }

    pub async fn click(&self, owner: &str, at: Spot, button: &str, times: u32) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        let (x, y, name) = t.spot(at).await?;
        t.click(x, y, button, times).await?;
        t.settle(false).await;
        t.view(&format!("Clicked {name}."), true).await
    }

    pub async fn hover(&self, owner: &str, at: Spot) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        let (x, y, name) = t.spot(at).await?;
        t.point(x, y, false).await;
        t.call("Input.dispatchMouseEvent", json!({"type": "mouseMoved", "x": x, "y": y})).await?;
        t.settle(false).await;
        t.view(&format!("Pointing at {name}."), true).await
    }

    pub async fn drag(&self, owner: &str, from: Spot, to: Spot) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        let (a, b, _) = t.spot(from).await?;
        let (c, d, _) = t.spot(to).await?;
        t.point(a, b, true).await;
        t.call("Input.dispatchMouseEvent", json!({"type": "mousePressed", "x": a, "y": b, "button": "left", "buttons": 1, "clickCount": 1})).await?;
        for i in 1..=16 {
            let k = i as f64 / 16.0;
            let (x, y) = (a + (c - a) * k, b + (d - b) * k);
            t.call("Input.dispatchMouseEvent", json!({"type": "mouseMoved", "x": x, "y": y, "button": "left", "buttons": 1})).await?;
            t.point(x, y, false).await;
        }
        t.call("Input.dispatchMouseEvent", json!({"type": "mouseReleased", "x": c, "y": d, "button": "left", "clickCount": 1})).await?;
        t.settle(false).await;
        t.view("Dragged.", true).await
    }

    /// Types into a field. With `clear`, replaces what's there. Dropdowns are set by option text.
    pub async fn type_text(&self, owner: &str, at: Option<Spot>, text: &str, clear: bool, submit: bool) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        if let Some(at) = at {
            if let Spot::Ref(n) = at {
                let set = t
                    .eval(&format!(
                        "(()=>{{const e=window.__ghost?.[{}];if(e?.tagName!=='SELECT')return null;const w={}.trim().toLowerCase();const o=[...e.options].find(o=>o.text.trim().toLowerCase()===w||o.value.toLowerCase()===w)||[...e.options].find(o=>o.text.toLowerCase().includes(w));if(!o)return 'none';e.value=o.value;e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}));return o.text}})()",
                        n.wrapping_sub(1),
                        json!(text)
                    ))
                    .await?;
                if let Some(s) = set.as_str() {
                    ensure!(s != "none", "The dropdown has no option \"{text}\".");
                    let (x, y, _) = t.spot(at).await?;
                    t.point(x, y, true).await;
                    t.settle(false).await;
                    return t.view(&format!("Chose \"{s}\"."), true).await;
                }
            }
            let (x, y, _) = t.spot(at).await?;
            t.click(x, y, "left", 1).await?;
        }
        if clear {
            t.key("ctrl+a").await?;
            t.key("delete").await?;
        }
        t.call("Input.insertText", json!({"text": text})).await?;
        if submit {
            t.key("enter").await?;
        }
        t.settle(false).await;
        t.view(if submit { "Typed and pressed Enter." } else { "Typed the text." }, true).await
    }

    pub async fn key(&self, owner: &str, keys: &str) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        for k in keys.split_whitespace() {
            t.key(k).await?;
        }
        t.settle(false).await;
        t.view(&format!("Pressed {keys}."), true).await
    }

    pub async fn scroll(&self, owner: &str, at: Option<Spot>, dx: f64, dy: f64) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        let size = t.state.lock().unwrap().size;
        let (x, y) = match at {
            Some(s) => { let p = t.spot(s).await?; (p.0, p.1) }
            None => (size.0 as f64 / 2.0, size.1 as f64 / 2.0),
        };
        t.point(x, y, false).await;
        t.call("Input.dispatchMouseEvent", json!({"type": "mouseWheel", "x": x, "y": y, "deltaX": dx * 120.0, "deltaY": dy * 120.0})).await?;
        tokio::time::sleep(Duration::from_millis(250)).await;
        t.settle(false).await;
        t.view("Scrolled.", true).await
    }

    pub async fn history(&self, owner: &str, back: bool) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        let h = t.call("Page.getNavigationHistory", json!({})).await?;
        let i = h["currentIndex"].as_i64().unwrap_or(0) + if back { -1 } else { 1 };
        let id = &h["entries"][usize::try_from(i).unwrap_or(usize::MAX)]["id"];
        ensure!(!id.is_null(), "There is no page to go to.");
        t.call("Page.navigateToHistoryEntry", json!({"entryId": id})).await?;
        t.settle(true).await;
        t.view("", true).await
    }

    pub async fn reload(&self, owner: &str) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        t.state.lock().unwrap().console.clear();
        t.call("Page.reload", json!({"ignoreCache": true})).await?;
        t.settle(true).await;
        t.view("Reloaded.", true).await
    }

    pub async fn resize(&self, owner: &str, width: u32, height: u32, dark: Option<bool>) -> anyhow::Result<View> {
        let t = self.tab(owner).await?;
        let (w, h) = if width == 0 { t.state.lock().unwrap().size } else { (width.clamp(240, 3840), height.clamp(240, 2400)) };
        t.call("Emulation.setDeviceMetricsOverride", json!({"width": w, "height": h, "deviceScaleFactor": 1, "mobile": w < 600})).await?;
        t.state.lock().unwrap().size = (w, h);
        if let Some(d) = dark {
            t.call("Emulation.setEmulatedMedia", json!({"features": [{"name": "prefers-color-scheme", "value": if d { "dark" } else { "light" }}]})).await?;
        }
        t.settle(false).await;
        t.view(&format!("The page is now {w}x{h}."), true).await
    }

    pub async fn eval(&self, owner: &str, code: &str) -> anyhow::Result<String> {
        let t = self.tab(owner).await?;
        let v = t.eval(code).await?;
        Ok(match v { Value::String(s) => s, Value::Null => "undefined".into(), v => serde_json::to_string_pretty(&v)? })
    }

    pub async fn console(&self, owner: &str) -> anyhow::Result<String> {
        let t = self.tab(owner).await?;
        let s = t.state.lock().unwrap();
        let mut out = s.console.join("\n");
        if !s.failed.is_empty() {
            out.push_str(&format!("\n\nFailed requests:\n{}", s.failed.join("\n")));
        }
        Ok(if out.trim().is_empty() { "The console is empty and no request failed.".into() } else { out.trim().into() })
    }

    /// The user's own mouse and keys from the live view, for signing in or helping out.
    pub async fn user_input(&self, owner: &str, v: &Value) -> anyhow::Result<()> {
        let t = self.tab(owner).await?;
        let (x, y) = (v["x"].as_f64().unwrap_or(0.0), v["y"].as_f64().unwrap_or(0.0));
        match v["kind"].as_str() {
            Some("click") => {
                for (kind, n) in [("mouseMoved", 0), ("mousePressed", 1), ("mouseReleased", 1)] {
                    t.call("Input.dispatchMouseEvent", json!({"type": kind, "x": x, "y": y, "button": if n == 1 { "left" } else { "none" }, "clickCount": n})).await?;
                }
            }
            Some("wheel") => {
                t.call("Input.dispatchMouseEvent", json!({"type": "mouseWheel", "x": x, "y": y, "deltaX": 0, "deltaY": v["dy"]})).await?;
            }
            Some("text") => {
                t.call("Input.insertText", json!({"text": v["text"]})).await?;
            }
            Some("key") => t.key(v["key"].as_str().unwrap_or("")).await?,
            _ => {}
        }
        if t.conn.live.is_some() {
            t.conn.follow(&t.sid);
        }
        Ok(())
    }

    /// Switches between a hidden browser and one with a window, keeping sign-ins.
    pub async fn set_visible(&self, on: bool) -> anyhow::Result<()> {
        if std::mem::replace(&mut *self.visible.lock().unwrap(), on) == on {
            return Ok(());
        }
        let mut open = vec![];
        let owners: Vec<String> = self.tabs.lock().unwrap().keys().cloned().collect();
        for o in owners {
            if let Ok(u) = self.eval(&o, "location.href").await {
                open.push((o, u));
            }
        }
        self.close().await;
        for (o, u) in open.into_iter().filter(|(_, u)| u != "about:blank") {
            let _ = self.open(&o, &u).await;
        }
        Ok(())
    }

    pub fn is_visible(&self) -> bool {
        *self.visible.lock().unwrap()
    }

    pub async fn close_tab(&self, owner: &str) {
        let Some(sid) = self.tabs.lock().unwrap().remove(owner) else { return };
        if let Some(r) = self.run.lock().await.as_ref() {
            let _ = r.conn.call(Some(&sid), "Page.close", json!({})).await;
        }
    }

    pub async fn close(&self) {
        let running = self.run.lock().await.take();
        self.tabs.lock().unwrap().clear();
        if let Some(mut r) = running {
            // A proper goodbye makes the browser write its cookies.
            let _ = tokio::time::timeout(Duration::from_secs(3), r.conn.call(None, "Browser.close", json!({}))).await;
            let _ = tokio::time::timeout(Duration::from_secs(4), r.child.wait()).await;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Spot {
    Ref(usize),
    Point(f64, f64),
}

struct Tab {
    conn: Arc<Conn>,
    sid: String,
    state: Arc<Mutex<TabState>>,
    owner: String,
    live: OnLive,
}

impl Tab {
    async fn call(&self, method: &str, params: Value) -> anyhow::Result<Value> {
        self.conn.call(Some(&self.sid), method, params).await
    }

    async fn eval(&self, code: &str) -> anyhow::Result<Value> {
        let r = self.call("Runtime.evaluate", json!({"expression": code, "returnByValue": true, "awaitPromise": true, "userGesture": true, "timeout": 20000, "replMode": true})).await?;
        if let Some(e) = r["exceptionDetails"].as_object() {
            bail!("{}", e["exception"]["description"].as_str().or(e["text"].as_str()).unwrap_or("The script failed."));
        }
        Ok(r["result"].get("value").cloned().unwrap_or_else(|| r["result"]["description"].clone()))
    }

    /// Waits for loading to finish and requests to calm down, but never long: some pages never go quiet.
    async fn settle(&self, navigating: bool) {
        let start = Instant::now();
        let limit = Duration::from_millis(if navigating { 12_000 } else { 3_500 });
        tokio::time::sleep(Duration::from_millis(if navigating { 250 } else { 120 })).await;
        while start.elapsed() < limit {
            let ready = tokio::time::timeout(Duration::from_secs(3), self.eval("document.readyState")).await.ok().and_then(|r| r.ok()).is_some_and(|v| v == "complete");
            let open = {
                let mut s = self.state.lock().unwrap();
                s.busy.retain(|_, t| t.elapsed().as_millis() < 2500);
                s.busy.len()
            };
            if ready && open == 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(80)).await;
        }
        // Two painted frames, so the picture shows the result.
        let _ = tokio::time::timeout(Duration::from_millis(600), self.eval("new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r(1))))")).await;
    }

    async fn view(&self, note: &str, picture: bool) -> anyhow::Result<View> {
        let p = self.eval(PAGE).await?;
        if self.conn.live.is_some() {
            self.conn.follow(&self.sid);
        }
        let jpeg = if picture { Some(self.shot(json!({"format": "jpeg", "quality": 80})).await?) } else { None };
        let (url, title) = (p["url"].as_str().unwrap_or("").to_string(), p["title"].as_str().unwrap_or("").to_string());
        (self.live)(Live::Page { tab: self.owner.clone(), url: url.clone(), title: title.clone() });
        let mut note = note.to_string();
        let (at, view, high) = (p["at"].as_i64().unwrap_or(0), p["view"].as_i64().unwrap_or(0), p["high"].as_i64().unwrap_or(0));
        if high > view + 40 {
            note.push_str(&format!(" The picture shows {at}-{} of {high} pixels.", at + view));
        }
        let mut s = self.state.lock().unwrap();
        for d in s.dialogs.drain(..) {
            note.push_str(&format!(" The page showed a message: {d}"));
        }
        let errors = s.console.iter().filter(|l| l.starts_with("error")).count();
        if errors > 0 {
            note.push_str(&format!(" The console has {errors} error{}: use the console action.", if errors == 1 { "" } else { "s" }));
        }
        Ok(View { title, url, text: p["text"].as_str().unwrap_or("").into(), jpeg, note: note.trim().into() })
    }

    async fn shot(&self, params: Value) -> anyhow::Result<Vec<u8>> {
        let r = self.call("Page.captureScreenshot", params).await?;
        Ok(base64::engine::general_purpose::STANDARD.decode(r["data"].as_str().unwrap_or(""))?)
    }

    async fn full_page(&self) -> anyhow::Result<Vec<u8>> {
        let m = self.call("Page.getLayoutMetrics", json!({})).await?;
        let (w, h) = (m["cssContentSize"]["width"].as_f64().unwrap_or(1280.0), m["cssContentSize"]["height"].as_f64().unwrap_or(800.0).min(12_000.0));
        let scale = (1_690_000.0 / (w * h)).sqrt().min(1.0);
        self.shot(json!({"format": "jpeg", "quality": 82, "captureBeyondViewport": true, "clip": {"x": 0, "y": 0, "width": w, "height": h, "scale": scale}})).await
    }

    async fn spot(&self, s: Spot) -> anyhow::Result<(f64, f64, String)> {
        match s {
            Spot::Point(x, y) => Ok((x, y, format!("{x},{y}"))),
            Spot::Ref(n) => {
                let v = self
                    .eval(&format!(
                        "(()=>{{const e=window.__ghost?.[{}];if(!e||!e.isConnected)return null;e.scrollIntoView({{block:'center',inline:'center',behavior:'instant'}});let b=e.getBoundingClientRect();if(e.tagName==='A'&&e.getClientRects().length)b=e.getClientRects()[0];let x=b.x+b.width/2,y=b.y+b.height/2,w=e.ownerDocument.defaultView;const root=e.getRootNode();const top=root.elementFromPoint?.(x,y);const over=top&&top!==e&&!e.contains(top)&&!top.contains(e)&&!(e.labels&&[...e.labels].some(l=>l.contains(top)));while(w!==window&&w.frameElement){{const f=w.frameElement.getBoundingClientRect();x+=f.x;y+=f.y;w=w.parent}}return{{x,y,name:(e.innerText||e.getAttribute('aria-label')||e.placeholder||e.tagName.toLowerCase()).trim().slice(0,60),over:over?(top.id?'#'+top.id:top.tagName.toLowerCase()+(typeof top.className==='string'&&top.className?'.'+top.className.split(' ')[0]:'')):null}}}})()",
                        n.wrapping_sub(1)
                    ))
                    .await?;
                ensure!(!v.is_null(), "[{n}] is no longer on the page. Look again to get current numbers.");
                if let Some(o) = v["over"].as_str() {
                    bail!("[{n}] is covered by {o}. Close or scroll what covers it first, or click a point.");
                }
                Ok((v["x"].as_f64().unwrap_or(0.0), v["y"].as_f64().unwrap_or(0.0), format!("\"{}\"", v["name"].as_str().unwrap_or(""))))
            }
        }
    }

    /// Shows the agent's cursor in the live view and gives it time to arrive.
    async fn point(&self, x: f64, y: f64, press: bool) {
        (self.live)(Live::Cursor { tab: self.owner.clone(), x, y, press });
    }

    async fn click(&self, x: f64, y: f64, button: &str, times: u32) -> anyhow::Result<()> {
        self.point(x, y, false).await;
        self.call("Input.dispatchMouseEvent", json!({"type": "mouseMoved", "x": x, "y": y})).await?;
        tokio::time::sleep(Duration::from_millis(180)).await;
        self.point(x, y, true).await;
        for i in 1..=times {
            for kind in ["mousePressed", "mouseReleased"] {
                self.call("Input.dispatchMouseEvent", json!({"type": kind, "x": x, "y": y, "button": button, "clickCount": i})).await?;
            }
        }
        Ok(())
    }

    async fn key(&self, combo: &str) -> anyhow::Result<()> {
        let mut parts: Vec<&str> = combo.split('+').filter(|p| !p.is_empty()).collect();
        let last = parts.pop().unwrap_or("+");
        let mut mods = 0;
        for p in &parts {
            mods |= match p.to_lowercase().as_str() {
                "alt" => 1,
                "ctrl" | "control" => 2,
                "meta" | "cmd" | "win" => 4,
                "shift" => 8,
                o => bail!("\"{o}\" isn't a modifier key."),
            };
        }
        let low = last.to_lowercase();
        let (key, code, vk, text) = match low.as_str() {
            "enter" | "return" => ("Enter", "Enter", 13, "\r"),
            "tab" => ("Tab", "Tab", 9, ""),
            "escape" | "esc" => ("Escape", "Escape", 27, ""),
            "backspace" => ("Backspace", "Backspace", 8, ""),
            "delete" | "del" => ("Delete", "Delete", 46, ""),
            "space" => (" ", "Space", 32, " "),
            "up" | "arrowup" => ("ArrowUp", "ArrowUp", 38, ""),
            "down" | "arrowdown" => ("ArrowDown", "ArrowDown", 40, ""),
            "left" | "arrowleft" => ("ArrowLeft", "ArrowLeft", 37, ""),
            "right" | "arrowright" => ("ArrowRight", "ArrowRight", 39, ""),
            "home" => ("Home", "Home", 36, ""),
            "end" => ("End", "End", 35, ""),
            "pageup" => ("PageUp", "PageUp", 33, ""),
            "pagedown" => ("PageDown", "PageDown", 34, ""),
            k if k.len() > 1 && k.starts_with('f') && k[1..].parse::<i32>().is_ok() => (last, last, 111 + k[1..].parse::<i32>()?, ""),
            k if k.chars().count() == 1 => (last, "", last.to_uppercase().chars().next().unwrap() as i32, if mods & 7 == 0 { last } else { "" }),
            k => bail!("Unknown key \"{k}\"."),
        };
        let commands = if mods == 2 && low == "a" { json!(["selectAll"]) } else { json!([]) };
        self.call("Input.dispatchKeyEvent", json!({"type": if text.is_empty() { "rawKeyDown" } else { "keyDown" }, "key": key, "code": code, "windowsVirtualKeyCode": vk, "modifiers": mods, "text": text, "commands": commands})).await?;
        self.call("Input.dispatchKeyEvent", json!({"type": "keyUp", "key": key, "code": code, "windowsVirtualKeyCode": vk, "modifiers": mods})).await?;
        Ok(())
    }
}

impl Conn {
    fn post(&self, sid: Option<&str>, id: u64, method: &str, params: Value) -> anyhow::Result<()> {
        let mut m = json!({"id": id, "method": method, "params": params});
        if let Some(s) = sid {
            m["sessionId"] = json!(s);
        }
        self.out.send(Message::text(m.to_string())).map_err(|_| anyhow!("The browser closed."))
    }

    async fn call(&self, sid: Option<&str>, method: &str, params: Value) -> anyhow::Result<Value> {
        if self.live.is_some() { self.translated(sid, method, params).await } else { self.send(sid, method, params).await }
    }

    async fn send(&self, sid: Option<&str>, method: &str, params: Value) -> anyhow::Result<Value> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.waiting.lock().unwrap().insert(id, tx);
        self.post(sid, id, method, params)?;
        match tokio::time::timeout(Duration::from_secs(40), rx).await {
            Ok(Ok(r)) => r.map_err(|e| anyhow!("{e}")),
            Ok(Err(_)) => bail!("The browser closed."),
            Err(_) => {
                self.waiting.lock().unwrap().remove(&id);
                bail!("The page didn't respond.")
            }
        }
    }

    fn receive(&self, v: Value, live: &OnLive) {
        if let Some(id) = v["id"].as_u64() {
            if let Some(tx) = self.waiting.lock().unwrap().remove(&id) {
                let _ = tx.send(match v["error"]["message"].as_str().or(v["message"].as_str()) {
                    Some(e) => Err(e.to_string()),
                    None => Ok(v["result"].clone()),
                });
            }
            return;
        }
        if self.live.is_some() {
            return self.heard(&v, live);
        }
        let Some(sid) = v["sessionId"].as_str() else { return };
        let Some(state) = self.tabs.lock().unwrap().get(sid).cloned() else { return };
        let p = &v["params"];
        let send = |method: &str, params: Value| {
            let _ = self.post(Some(sid), self.next.fetch_add(1, Ordering::Relaxed), method, params);
        };
        let mut s = state.lock().unwrap();
        match v["method"].as_str().unwrap_or("") {
            "Page.screencastFrame" => {
                send("Page.screencastFrameAck", json!({"sessionId": p["sessionId"]}));
                let tab = self.names.lock().unwrap().get(sid).cloned().unwrap_or_default();
                live(Live::Frame { tab, data: p["data"].as_str().unwrap_or("").into(), width: p["metadata"]["deviceWidth"].as_f64().unwrap_or(0.0) as u32, height: p["metadata"]["deviceHeight"].as_f64().unwrap_or(0.0) as u32 });
            }
            "Page.javascriptDialogOpening" => {
                s.dialogs.push(format!("\"{}\" ({})", p["message"].as_str().unwrap_or(""), p["type"].as_str().unwrap_or("")));
                // An open dialog freezes the page. Alerts are acknowledged, questions are declined.
                send("Page.handleJavaScriptDialog", json!({"accept": matches!(p["type"].as_str(), Some("alert" | "beforeunload"))}));
            }
            "Page.loadEventFired" => s.loads += 1,
            "Runtime.consoleAPICalled" => {
                let text: Vec<String> = p["args"].as_array().into_iter().flatten().map(|a| a["value"].as_str().map(String::from).or_else(|| a["description"].as_str().map(String::from)).unwrap_or_else(|| a["value"].to_string())).collect();
                s.log(format!("{}: {}", p["type"].as_str().unwrap_or("log"), text.join(" ")));
            }
            "Runtime.exceptionThrown" => {
                let d = &p["exceptionDetails"];
                s.log(format!("error: {} ({}:{})", d["exception"]["description"].as_str().or(d["text"].as_str()).unwrap_or(""), d["url"].as_str().unwrap_or(""), d["lineNumber"].as_i64().unwrap_or(0) + 1));
            }
            "Log.entryAdded" if p["entry"]["level"] == "error" => s.log(format!("error: {} {}", p["entry"]["text"].as_str().unwrap_or(""), p["entry"]["url"].as_str().unwrap_or(""))),
            "Network.requestWillBeSent" if p["type"] != "WebSocket" && p["type"] != "EventSource" => {
                s.busy.insert(p["requestId"].as_str().unwrap_or("").into(), Instant::now());
            }
            "Network.loadingFinished" => {
                s.busy.remove(p["requestId"].as_str().unwrap_or(""));
            }
            "Network.loadingFailed" => {
                s.busy.remove(p["requestId"].as_str().unwrap_or(""));
                if p["canceled"] != true && s.failed.len() < 40 {
                    s.failed.push(p["errorText"].as_str().unwrap_or("failed").into());
                }
            }
            _ => {}
        }
    }
}

impl TabState {
    fn log(&mut self, line: String) {
        if self.console.len() >= 200 {
            self.console.remove(0);
        }
        self.console.push(line.chars().take(600).collect());
    }
}
