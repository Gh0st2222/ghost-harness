//! Streaming chat completions, with the retries a long agent run needs.

use crate::config::Settings;
use crate::history::{to_messages, Entry, Pictures, ToolCall, Usage};
use crate::models::Model;
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub enum Delta<'a> {
    Reasoning(&'a str),
    Text(&'a str),
    /// A tool call is being written: its name and how much has arrived.
    Call(&'a str, usize),
    Retry(String),
}

#[derive(Default, Debug)]
pub struct Reply {
    pub reasoning: String,
    pub text: String,
    pub calls: Vec<ToolCall>,
    pub usage: Usage,
    pub finish: String,
    pub stopped: bool,
    pub think_ms: u64,
}

pub struct Request<'a> {
    pub settings: &'a Settings,
    pub model: &'a Model,
    pub effort: &'a str,
    pub session: &'a str,
    pub system: &'a str,
    pub entries: &'a [Entry],
    pub tools: &'a [Value],
}

pub struct Provider {
    pub http: reqwest::Client,
    /// Set once a server has refused pictures inside tool results.
    pictures_after: AtomicBool,
}

const TRIES: u32 = 6;

impl Provider {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("ghost-harness/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(20))
            .tcp_keepalive(Duration::from_secs(30))
            .build()
            .expect("http client");
        Self { http, pictures_after: AtomicBool::new(false) }
    }

    pub async fn stream(&self, r: &Request<'_>, cancel: &CancellationToken, on: &mut (dyn FnMut(Delta) + Send)) -> anyhow::Result<Reply> {
        let Some(key) = r.settings.key() else {
            anyhow::bail!("No API key yet. Open Settings and connect your account.");
        };
        let mut attempt = 0;
        loop {
            attempt += 1;
            let mut begun = false;
            let result = {
                let mut watch = |d: Delta| {
                    begun = true;
                    on(d)
                };
                self.once(r, &key, cancel, &mut watch).await
            };
            let fail = match result {
                Ok(reply) => return Ok(reply),
                Err(f) => f,
            };
            if fail.pictures && !self.pictures_after.swap(true, Ordering::Relaxed) {
                continue;
            }
            // Once text has reached the screen a retry would repeat it, so the interface is told to start that message over.
            if !fail.retry || attempt >= TRIES {
                anyhow::bail!(fail.text);
            }
            let wait = fail.after.unwrap_or_else(|| Duration::from_millis((800 * 2u64.pow(attempt - 1)).min(30_000) + fastrand::u64(..400)));
            on(Delta::Retry(format!("{} Trying again in {}s.", if begun { "The connection dropped." } else { &fail.text }, wait.as_secs().max(1))));
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = cancel.cancelled() => return Ok(Reply { stopped: true, ..Default::default() }),
            }
        }
    }

    async fn once(&self, r: &Request<'_>, key: &str, cancel: &CancellationToken, on: &mut (dyn FnMut(Delta) + Send)) -> Result<Reply, Failure> {
        let pictures = match (r.model.vision, self.pictures_after.load(Ordering::Relaxed)) {
            (false, _) => Pictures::None,
            (true, true) => Pictures::AfterTool,
            (true, false) => Pictures::InTool,
        };
        let mut body = json!({
            "model": r.model.id,
            "messages": to_messages(r.system, r.entries, pictures),
            "stream": true,
            "stream_options": {"include_usage": true},
            "max_tokens": r.model.output.clamp(4_096, 64_000),
        });
        if !r.tools.is_empty() {
            body["tools"] = json!(r.tools);
        }
        if r.model.efforts.iter().any(|e| e == r.effort) {
            body["reasoning_effort"] = json!(r.effort);
        }
        let send = self
            .http
            .post(format!("{}/chat/completions", r.settings.base_url()))
            .bearer_auth(key)
            .header("x-opencode-session", r.session)
            .json(&body)
            .send();
        let res = tokio::select! {
            r = tokio::time::timeout(Duration::from_secs(180), send) => r.map_err(|_| Failure::soft("The model didn't answer in three minutes."))?.map_err(|e| Failure::soft(network(&e)))?,
            _ = cancel.cancelled() => return Ok(Reply { stopped: true, ..Default::default() }),
        };
        if !res.status().is_success() {
            return Err(Failure::from_response(res, r).await);
        }

        let mut reply = Reply::default();
        let mut stream = res.bytes_stream();
        let mut buf: Vec<u8> = vec![];
        let started = std::time::Instant::now();
        let mut done = false;
        while !done {
            let chunk = tokio::select! {
                c = tokio::time::timeout(Duration::from_secs(150), stream.next()) => c.map_err(|_| Failure::soft("The model stopped sending."))?,
                _ = cancel.cancelled() => {
                    reply.stopped = true;
                    reply.calls.clear();
                    return Ok(reply);
                }
            };
            match chunk {
                Some(Ok(b)) => buf.extend_from_slice(&b),
                Some(Err(e)) => return Err(Failure::soft(network(&e))),
                None => done = true,
            }
            while let Some(end) = buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buf.drain(..=end).collect();
                let line = String::from_utf8_lossy(&line);
                let Some(data) = line.trim().strip_prefix("data:") else { continue };
                if data.trim() == "[DONE]" {
                    done = true;
                    break;
                }
                let Ok(v) = serde_json::from_str::<Value>(data.trim()) else { continue };
                if let Some(msg) = v["error"]["message"].as_str() {
                    return Err(Failure::soft(msg));
                }
                take(&v, &mut reply, started, on);
            }
        }
        reply.calls.retain(|c| !c.name.is_empty());
        for c in &mut reply.calls {
            if c.id.is_empty() {
                c.id = crate::util::id("call");
            }
        }
        if reply.finish.is_empty() && reply.calls.is_empty() && reply.text.is_empty() {
            return Err(Failure::soft("The reply ended before it began."));
        }
        if reply.finish.is_empty() {
            return Err(Failure::soft("The reply was cut off."));
        }
        reply.usage.cost = r.model.cost(&reply.usage);
        Ok(reply)
    }
}

fn take(v: &Value, reply: &mut Reply, started: std::time::Instant, on: &mut (dyn FnMut(Delta) + Send)) {
    let u = &v["usage"];
    if u.is_object() {
        reply.usage.input = u["prompt_tokens"].as_u64().unwrap_or(0);
        reply.usage.output = u["completion_tokens"].as_u64().unwrap_or(0);
        reply.usage.cached = u["prompt_cache_hit_tokens"].as_u64().or(u["prompt_tokens_details"]["cached_tokens"].as_u64()).unwrap_or(0);
    }
    let choice = &v["choices"][0];
    let d = &choice["delta"];
    if let Some(s) = d["reasoning_content"].as_str().or(d["reasoning"].as_str()).filter(|s| !s.is_empty()) {
        reply.reasoning.push_str(s);
        reply.think_ms = started.elapsed().as_millis() as u64;
        on(Delta::Reasoning(s));
    }
    if let Some(s) = d["content"].as_str().filter(|s| !s.is_empty()) {
        reply.text.push_str(s);
        on(Delta::Text(s));
    }
    for c in d["tool_calls"].as_array().into_iter().flatten() {
        let at = c["index"].as_u64().unwrap_or(0).min(63) as usize;
        if reply.calls.len() <= at {
            reply.calls.resize(at + 1, ToolCall::default());
        }
        let call = &mut reply.calls[at];
        if let Some(id) = c["id"].as_str().filter(|s| !s.is_empty()) {
            call.id = id.into();
        }
        if let Some(n) = c["function"]["name"].as_str().filter(|s| !s.is_empty()) {
            call.name = n.into();
        }
        if let Some(a) = c["function"]["arguments"].as_str() {
            call.args.push_str(a);
        }
        on(Delta::Call(&call.name, call.args.len()));
    }
    if let Some(f) = choice["finish_reason"].as_str() {
        reply.finish = f.into();
    }
}

struct Failure {
    text: String,
    retry: bool,
    after: Option<Duration>,
    pictures: bool,
}

impl Failure {
    fn soft(text: impl Into<String>) -> Self {
        Self { text: text.into(), retry: true, after: None, pictures: false }
    }

    async fn from_response(res: reqwest::Response, r: &Request<'_>) -> Self {
        let code = res.status().as_u16();
        let after = res.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse().ok()).map(Duration::from_secs);
        let body = res.text().await.unwrap_or_default();
        let said = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| v["error"]["message"].as_str().or(v["message"].as_str()).or(v["error"].as_str()).map(String::from))
            .unwrap_or_else(|| crate::util::clip(body.trim(), 300));
        let low = said.to_lowercase();
        let has_pictures = r.entries.iter().any(|e| matches!(e, Entry::Tool { images, .. } if !images.is_empty()));
        let hint = match code {
            401 => "The API key was refused. Check it in Settings.",
            402 => "This account has no usage left.",
            403 if low.contains("region") || low.contains("privacy") => "DeepSeek runs in the Global region. In the OpenCode Console, open Settings > Privacy and select Global under Regions.",
            // A long wait means a plan limit, not a busy server.
            429 if after.is_some_and(|a| a.as_secs() > 90) => "You've reached a usage limit of your plan.",
            _ => "",
        };
        let limit = code == 429 && after.is_some_and(|a| a.as_secs() > 90);
        Self {
            text: format!("{hint}{}{said} (HTTP {code})", if hint.is_empty() { "" } else { " " }),
            retry: matches!(code, 408 | 409 | 425 | 429 | 500..=599) && !limit,
            after,
            pictures: matches!(code, 400 | 422) && has_pictures && (low.contains("image") || low.contains("content")),
        }
    }
}

fn network(e: &reqwest::Error) -> String {
    if e.is_connect() { "Can't reach the model server. Check your internet connection.".into() } else { "The connection to the model dropped.".into() }
}
