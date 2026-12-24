//! A small client for Model Context Protocol servers, over a child process or HTTP.

use crate::config::McpServer;
use crate::shell::job;
use anyhow::{anyhow, bail};
use base64::Engine as _;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::oneshot;

const VERSION: &str = "2025-06-18";

type Waiting = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

enum Link {
    Child { stdin: Arc<tokio::sync::Mutex<tokio::process::ChildStdin>>, waiting: Waiting, gone: Arc<AtomicBool>, said: Arc<Mutex<String>>, _child: tokio::process::Child, _job: Option<job::Job> },
    Http { client: reqwest::Client, url: String, headers: BTreeMap<String, String>, session: Mutex<Option<String>> },
}

pub struct Client {
    link: Link,
    next: AtomicU64,
    pub config: McpServer,
    pub tools: Vec<Value>,
}

impl Client {
    pub async fn connect(cfg: &McpServer) -> anyhow::Result<Self> {
        let link = if !cfg.url.is_empty() {
            Link::Http { client: reqwest::Client::new(), url: cfg.url.clone(), headers: cfg.headers.clone(), session: Mutex::new(None) }
        } else {
            anyhow::ensure!(!cfg.command.trim().is_empty(), "it needs a command or a url");
            let program = find_program(&cfg.command).ok_or_else(|| anyhow!("{} isn't installed or isn't on the PATH", cfg.command))?;
            let mut cmd = tokio::process::Command::new(program);
            cmd.args(&cfg.args).envs(&cfg.env).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
            #[cfg(windows)]
            cmd.creation_flags(crate::util::NO_WINDOW);
            let mut child = cmd.spawn()?;
            // A .cmd starts the real server as its child. The job ends both together with Ghost.
            let _job = job::Job::new().inspect(|j| {
                if let Some(h) = child.raw_handle() {
                    j.add(h);
                }
            });
            let waiting: Waiting = Default::default();
            let gone = Arc::new(AtomicBool::new(false));
            let stdin = Arc::new(tokio::sync::Mutex::new(child.stdin.take().ok_or_else(|| anyhow!("no input"))?));
            let said = Arc::new(Mutex::new(String::new()));
            if let Some(err) = child.stderr.take() {
                let said = said.clone();
                tokio::spawn(async move {
                    let mut lines = BufReader::new(err).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        if !line.trim().is_empty() {
                            *said.lock().unwrap() = line.trim().chars().take(300).collect();
                        }
                    }
                });
            }
            let (over, back) = (gone.clone(), stdin.clone());
            let (w, out) = (waiting.clone(), child.stdout.take().ok_or_else(|| anyhow!("no output"))?);
            tokio::spawn(async move {
                let mut lines = BufReader::new(out).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                    if v["method"].is_string() && !v["id"].is_null() {
                        // The server asks something. Only a ping has an answer here.
                        let answer = if v["method"] == "ping" { json!({"jsonrpc": "2.0", "id": v["id"], "result": {}}) } else { json!({"jsonrpc": "2.0", "id": v["id"], "error": {"code": -32601, "message": "Not supported"}}) };
                        let back = back.clone();
                        tokio::spawn(async move { back.lock().await.write_all(format!("{answer}\n").as_bytes()).await });
                        continue;
                    }
                    if let Some(tx) = v["id"].as_u64().filter(|_| v["method"].is_null()).and_then(|id| w.lock().unwrap().remove(&id)) {
                        let _ = tx.send(v);
                    }
                }
                // Dropping the senders tells everyone still waiting that the server is gone.
                let mut w = w.lock().unwrap();
                over.store(true, Ordering::SeqCst);
                w.clear();
            });
            Link::Child { stdin, waiting, gone, said, _child: child, _job }
        };
        let mut me = Self { link, next: AtomicU64::new(1), config: cfg.clone(), tools: vec![] };
        me.request("initialize", json!({"protocolVersion": VERSION, "capabilities": {}, "clientInfo": {"name": "ghost-harness", "version": env!("CARGO_PKG_VERSION")}}), 60).await?;
        me.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await?;
        let mut params = json!({});
        // Long lists come in pages.
        for _ in 0..20 {
            let list = me.request("tools/list", params, 30).await?;
            me.tools.extend(list["tools"].as_array().cloned().unwrap_or_default());
            match list["nextCursor"].as_str() {
                Some(c) => params = json!({"cursor": c}),
                None => break,
            }
        }
        Ok(me)
    }

    pub fn alive(&self) -> bool {
        !matches!(&self.link, Link::Child { gone, .. } if gone.load(Ordering::SeqCst))
    }

    async fn send(&self, msg: Value) -> anyhow::Result<Option<Value>> {
        match &self.link {
            Link::Child { stdin, .. } => {
                let mut line = serde_json::to_vec(&msg)?;
                line.push(b'\n');
                let mut s = stdin.lock().await;
                s.write_all(&line).await?;
                s.flush().await?;
                Ok(None)
            }
            Link::Http { client, url, headers, session } => {
                let mut req = client.post(url).header("Accept", "application/json, text/event-stream").json(&msg);
                if msg["method"] != "initialize" {
                    req = req.header("MCP-Protocol-Version", VERSION);
                }
                for (k, v) in headers {
                    req = req.header(k, v);
                }
                if let Some(s) = session.lock().unwrap().clone() {
                    req = req.header("Mcp-Session-Id", s);
                }
                let res = req.send().await?;
                if !res.status().is_success() {
                    bail!("the server answered HTTP {}", res.status().as_u16());
                }
                if let Some(s) = res.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()) {
                    *session.lock().unwrap() = Some(s.into());
                }
                let text = res.text().await?;
                let answers = |v: &Value| v["id"] == msg["id"] && v["method"].is_null();
                let direct = serde_json::from_str::<Value>(&text).ok().filter(answers);
                Ok(direct.or_else(|| text.lines().filter_map(|l| serde_json::from_str::<Value>(l.strip_prefix("data:")?.trim()).ok()).find(answers)))
            }
        }
    }

    async fn request(&self, method: &str, params: Value, secs: u64) -> anyhow::Result<Value> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let work = async {
            match &self.link {
                Link::Child { waiting, gone, said, .. } => {
                    let (tx, rx) = oneshot::channel();
                    {
                        let mut w = waiting.lock().unwrap();
                        if !gone.load(Ordering::SeqCst) {
                            w.insert(id, tx);
                        }
                    }
                    let sent = self.send(msg).await;
                    match rx.await {
                        Ok(v) if sent.is_ok() => Ok(v),
                        _ => {
                            // Its last words usually arrive a moment after it ends.
                            tokio::time::sleep(Duration::from_millis(150)).await;
                            let said = said.lock().unwrap().clone();
                            Err(if said.is_empty() { anyhow!("the server stopped") } else { anyhow!("the server stopped: {said}") })
                        }
                    }
                }
                Link::Http { .. } => self.send(msg).await?.ok_or_else(|| anyhow!("the server sent no answer")),
            }
        };
        let v = tokio::time::timeout(Duration::from_secs(secs), work).await.map_err(|_| anyhow!("no answer after {secs}s"))??;
        if let Some(e) = v["error"]["message"].as_str() {
            bail!("{e}");
        }
        Ok(v["result"].clone())
    }

    pub async fn call(&self, tool: &str, args: Value) -> anyhow::Result<(String, Vec<Vec<u8>>, bool)> {
        let r = self.request("tools/call", json!({"name": tool, "arguments": args}), 300).await?;
        let (mut text, mut images) = (String::new(), vec![]);
        for part in r["content"].as_array().into_iter().flatten() {
            match part["type"].as_str() {
                Some("image") => images.extend(part["data"].as_str().and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok())),
                Some("resource") => text.push_str(part["resource"]["text"].as_str().unwrap_or("")),
                _ => text.push_str(part["text"].as_str().unwrap_or("")),
            }
            text.push('\n');
        }
        if text.trim().is_empty() && !r["structuredContent"].is_null() {
            text = r["structuredContent"].to_string();
        }
        Ok((text.trim().to_string(), images, !r["isError"].as_bool().unwrap_or(false)))
    }
}

/// The full path of a program, the way the command line would find it. npx and friends are .cmd files,
/// which Windows starts only when the whole name is given.
pub(crate) fn find_program(name: &str) -> Option<PathBuf> {
    let name = name.trim().trim_matches('"');
    let ends: Vec<String> = std::iter::once(String::new()).filter(|_| Path::new(name).extension().is_some()).chain([".exe", ".cmd", ".bat", ".com"].map(String::from)).collect();
    let here = if name.contains(['/', '\\']) { vec![PathBuf::new()] } else { std::env::split_paths(&std::env::var_os("PATH")?).collect() };
    here.iter().flat_map(|d| ends.iter().map(move |e| d.join(format!("{name}{e}")))).find(|p| p.is_file())
}

/// The name a server's tool has for the model. The API allows letters, digits, dash and underscore, up to 64.
pub fn tool_name(server: &str, tool: &str) -> String {
    let clean = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect::<String>();
    format!("mcp__{}__{}", clean(server), clean(tool)).chars().take(64).collect()
}
