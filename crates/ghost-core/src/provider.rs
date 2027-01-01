//! Requests to the model, whatever service it comes from, with the retries a long agent run needs.

use crate::config::Settings;
use crate::history::{Entry, Native, ToolCall, Usage};
use crate::models::Model;
use crate::services::{Api, Service};
use crate::wire::{self, Quirks, Reader};
use futures_util::StreamExt;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::Notify;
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
    /// What the service wants back exactly as it was.
    pub native: Option<Native>,
    /// The price, if the service names it.
    pub billed: Option<f64>,
    /// The Pro gateway's receipt for this call, when it came through the gateway.
    pub pro: Option<crate::pro::ProUse>,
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
    /// What each model's service has refused, so the next request leaves it out from the start.
    quirks: Mutex<HashMap<String, Quirks>>,
    /// How many calls may be in flight through a Pro plan's gateway at once.
    pro_gate: ProGate,
}

/// How many model calls may be on their way through a Pro plan's gateway at once. The gateway refuses more than the
/// plan's `max_parallel` with 429, and a PullPatrol review makes several calls at once (three reviewers, then a lead),
/// so calls wait here for a free slot instead of running into that refusal. Zero means no plan is known and nothing waits.
#[derive(Default)]
struct ProGate {
    /// (limit, calls inside).
    state: Mutex<(usize, usize)>,
    free: Notify,
}

/// A call's place in the gate; leaving gives it back.
struct ProPlace<'a>(&'a ProGate);

impl Drop for ProPlace<'_> {
    fn drop(&mut self) {
        self.0.state.lock().unwrap().1 -= 1;
        self.0.free.notify_waiters();
    }
}

impl ProGate {
    fn set_limit(&self, limit: usize) {
        self.state.lock().unwrap().0 = limit;
        self.free.notify_waiters();
    }

    /// Waits for a free slot. None when the work was stopped while waiting.
    async fn enter(&self, cancel: &CancellationToken) -> Option<ProPlace<'_>> {
        loop {
            let wake = self.free.notified();
            tokio::pin!(wake);
            wake.as_mut().enable();
            {
                let mut s = self.state.lock().unwrap();
                if s.0 == 0 || s.1 < s.0 {
                    s.1 += 1;
                    return Some(ProPlace(self));
                }
            }
            tokio::select! {
                _ = &mut wake => {}
                _ = cancel.cancelled() => return None,
            }
        }
    }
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
        Self { http, quirks: Default::default(), pro_gate: Default::default() }
    }

    /// Sets how many calls may be in flight through the Pro gateway at once: the plan's `max_parallel`, or 0 for no plan.
    pub fn set_pro_parallel(&self, limit: usize) {
        self.pro_gate.set_limit(limit);
    }

    pub async fn stream(&self, r: &Request<'_>, cancel: &CancellationToken, on: &mut (dyn FnMut(Delta) + Send)) -> anyhow::Result<Reply> {
        let Some(service) = r.settings.service(r.model.service()) else {
            anyhow::bail!("The model of this session comes from a service that isn't connected any more. Choose another model below the message box.");
        };
        let key = r.settings.key(&service);
        if key.is_none() && !service.keyless {
            anyhow::bail!("There is no API key for {} yet. Open Settings and connect it.", service.name);
        }
        // A call through the Pro gateway keeps its place for the whole stream, retries included.
        let _place = if service.pro() {
            match self.pro_gate.enter(cancel).await {
                Some(p) => Some(p),
                None => return Ok(Reply { stopped: true, ..Default::default() }),
            }
        } else {
            None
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
                self.once(r, &service, key.as_deref(), cancel, &mut watch).await
            };
            let fail = match result {
                Ok(reply) => return Ok(reply),
                Err(f) => f,
            };
            // The service doesn't know a part of the request. Without it, it may work.
            if let Some(q) = fail.quirk {
                if self.quirks.lock().unwrap().entry(r.model.id.clone()).or_default().insert(q) {
                    attempt -= 1;
                    continue;
                }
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

    async fn once(&self, r: &Request<'_>, service: &Service, key: Option<&str>, cancel: &CancellationToken, on: &mut (dyn FnMut(Delta) + Send)) -> Result<Reply, Failure> {
        let quirks = self.quirks.lock().unwrap().get(&r.model.id).cloned().unwrap_or_default();
        let base = r.model.base(service);
        let (path, body, mut reader): (_, _, Box<dyn Reader>) = match r.model.api {
            Api::Chat => ("chat/completions", wire::chat::body(r, &service.id, &quirks), Box::<wire::chat::Read>::default()),
            Api::Messages => ("messages", wire::messages::body(r, &service.id, &quirks), Box::<wire::messages::Read>::default()),
            Api::Responses => ("responses", wire::responses::body(r, &service.id, &quirks), Box::<wire::responses::Read>::default()),
        };
        let mut send = sign(self.http.post(format!("{base}/{path}")), service, r.model.api, key);
        if r.model.api == Api::Messages {
            let betas = wire::messages::betas(&body);
            if !betas.is_empty() {
                send = send.header("anthropic-beta", betas.join(","));
            }
        }
        if service.opencode() {
            send = send.header("x-opencode-session", r.session);
        }
        // A model on this computer may have to be loaded first, and OpenAI is silent while it thinks.
        let near = service.keyless;
        let (first, next) = (Duration::from_secs(if near { 900 } else { 180 }), Duration::from_secs(if near || r.model.api == Api::Responses { 900 } else { 150 }));
        let send = send.json(&body).send();
        let res = tokio::select! {
            r = tokio::time::timeout(first, send) => r.map_err(|_| Failure::soft("The model didn't answer in time."))?.map_err(|e| Failure::soft(network(&e, service)))?,
            _ = cancel.cancelled() => return Ok(Reply { stopped: true, ..Default::default() }),
        };
        if !res.status().is_success() {
            return Err(Failure::from_response(res, r, service, &body, &quirks).await);
        }

        let mut reply = Reply::default();
        let mut stream = res.bytes_stream();
        let mut buf: Vec<u8> = vec![];
        let mut done = false;
        while !done {
            let chunk = tokio::select! {
                c = tokio::time::timeout(next, stream.next()) => c.map_err(|_| Failure::soft("The model stopped sending."))?,
                _ = cancel.cancelled() => {
                    reply.stopped = true;
                    reply.calls.clear();
                    return Ok(reply);
                }
            };
            match chunk {
                Some(Ok(b)) => buf.extend_from_slice(&b),
                Some(Err(e)) => return Err(Failure::soft(network(&e, service))),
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
                if let Some(msg) = v["error"]["message"].as_str().filter(|_| r.model.api == Api::Chat) {
                    return Err(Failure::soft(msg));
                }
                reader.take(&v, &mut reply, on)?;
            }
        }
        reader.end(r, &mut reply);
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
        let listed = r.model.cost(&reply.usage);
        // A Pro call is part of the plan and costs the user nothing extra, so the app's own money counters (session spend,
        // the sleeping budget, the "spent" totals) only ever count their own services. The gateway settles the real bill.
        reply.usage.cost = if service.pro() { 0.0 } else { price(reply.billed, listed) };
        Ok(reply)
    }
}

/// What a reply cost. Some services, such as OpenCode Go, name a price of 0 because a subscription covers it.
/// It still uses up the subscription, so then the list price counts, which is 0 too for a model that is really free.
fn price(billed: Option<f64>, listed: f64) -> f64 {
    billed.filter(|b| *b > 0.0).unwrap_or(listed)
}

/// Adds the key in the way each format wants it.
pub fn sign(req: reqwest::RequestBuilder, service: &Service, api: Api, key: Option<&str>) -> reqwest::RequestBuilder {
    let own = service.id == "anthropic";
    let req = if api == Api::Messages { req.header("anthropic-version", if own { "2026-10-21" } else { "2023-06-01" }) } else { req };
    match key {
        Some(k) if own => req.header("x-api-key", k),
        Some(k) if api == Api::Messages => req.header("x-api-key", k).bearer_auth(k),
        Some(k) => req.bearer_auth(k),
        None => req,
    }
}

#[derive(Debug)]
pub struct Failure {
    pub text: String,
    retry: bool,
    after: Option<Duration>,
    /// What to leave out next time.
    quirk: Option<String>,
}

impl Failure {
    pub fn soft(text: impl Into<String>) -> Self {
        Self { text: text.into(), retry: true, after: None, quirk: None }
    }

    /// Trying again wouldn't change it.
    pub fn hard(text: impl Into<String>) -> Self {
        Self { retry: false, ..Self::soft(text) }
    }

    async fn from_response(res: reqwest::Response, r: &Request<'_>, service: &Service, sent: &Value, quirks: &Quirks) -> Self {
        let code = res.status().as_u16();
        let after = res.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse().ok()).map(Duration::from_secs);
        let body = res.text().await.unwrap_or_default();
        let v: Value = serde_json::from_str(&body).unwrap_or_default();
        // Google wraps it in a list.
        let v = if v.is_array() { &v[0] } else { &v };
        let mut said = v["error"]["message"].as_str().or(v["message"].as_str()).or(v["error"].as_str()).or(v["detail"].as_str()).map(String::from).unwrap_or_else(|| crate::util::clip(body.trim(), 300));
        // OpenRouter puts the reason of the service behind it into a second place.
        if let Some(raw) = v["error"]["metadata"]["raw"].as_str() {
            said = format!("{said}: {}", crate::util::clip(raw, 300));
        }
        let low = said.to_lowercase();
        // The Pro gateway names the reason in `error.code` with sentences meant for the user. Those are final.
        if service.pro() {
            if let Some(f) = pro_failure(&v["error"]) {
                return f;
            }
        }
        let limit = code == 429 && (after.is_some_and(|a| a.as_secs() > 90) || low.contains("insufficient_quota") || low.contains("exceeded your current quota"));
        let hint = match code {
            401 => format!("The API key for {} was refused. Check it in Settings.", service.name),
            402 => format!("Your account at {} has no credit left.", service.name),
            403 if service.opencode() && (low.contains("region") || low.contains("privacy")) => "This model runs in another region. In the OpenCode Console, open Settings > Privacy and select Global under Regions.".into(),
            // A long wait means a plan limit, not a busy server.
            429 if limit => format!("You've reached a usage limit of your account at {}.", service.name),
            _ => String::new(),
        };
        Self {
            text: format!("{hint}{}{said} (HTTP {code})", if hint.is_empty() { "" } else { " " }),
            retry: matches!(code, 408 | 409 | 425 | 429 | 500..=599) && !limit,
            after,
            quirk: if matches!(code, 400 | 422) { quirk(&low, r, sent, quirks) } else { None },
        }
    }
}

/// A Pro gateway refusal with its own code (plan limits, billing, sign-out). Never retried.
fn pro_failure(err: &Value) -> Option<Failure> {
    let kind = err["code"].as_str().unwrap_or("");
    let message = err["message"].as_str().unwrap_or("").trim();
    let reset = err["reset_at"].as_str();
    let text = match kind {
        "limit_5h" | "limit_week" | "limit_month" => {
            if !message.is_empty() {
                crate::util::local_times(message)
            } else {
                crate::util::local_times(&format!("You've reached this plan's AI limit.{}{}", if reset.is_some() { " It frees up at " } else { "" }, reset.unwrap_or("")))
            }
        }
        "subscription_paused" => format!("Your {} subscription is paused. Check billing in Settings.", crate::services::pro_name()),
        "plan_concurrency_limit" => {
            if message.is_empty() {
                "This plan is running as many requests at once as it allows. Wait for one to finish or upgrade.".into()
            } else {
                message.to_string()
            }
        }
        "bad_device_token" => format!("{} was signed out. Reconnect it in Settings.", crate::services::pro_name()),
        _ => return None,
    };
    Some(Failure { text, retry: false, after: None, quirk: None })
}

/// The part of the request that the service complains about, if it can do without it.
fn quirk(said: &str, r: &Request<'_>, sent: &Value, known: &Quirks) -> Option<String> {
    let new = |q: &str| !known.contains(q);
    if r.model.api == Api::Messages && ["different conversation", "block_binding", "thinking block"].iter().any(|w| said.contains(w)) && !wire::messages::drops(known, r.session) {
        return Some(format!("binding {}", r.session));
    }
    if said.contains("'user' after role 'tool'") && new("bridge") {
        return Some("bridge".into());
    }
    let fields: &[&str] = match r.model.api {
        Api::Chat => &["stream_options", "reasoning_details", "reasoning_content", "reasoning_effort", "extra_content", "cache_control", "max_tokens"],
        Api::Messages => &["fallbacks", "eager_input_streaming", "cache_control", "display", "effort", "output_config", "thinking"],
        Api::Responses => &["encrypted_content", "prompt_cache_key", "summary", "max_output_tokens", "effort"],
    };
    let text = sent.to_string();
    let field = fields.iter().find(|f| said.contains(**f) && text.contains(&format!("\"{f}\"")));
    if let Some(f) = field.map(|f| if *f == "output_config" { "effort" } else { f }).filter(|f| new(f)) {
        return Some(f.into());
    }
    let pictures = r.model.api == Api::Chat && r.entries.iter().any(|e| matches!(e, Entry::Tool { images, .. } if !images.is_empty()));
    (pictures && new("pictures") && (said.contains("image") || said.contains("content"))).then(|| "pictures".into())
}

fn network(e: &reqwest::Error, service: &Service) -> String {
    match e.is_connect() {
        true if service.keyless => format!("Can't reach {} at {}. Is it running?", service.name, service.base()),
        true => format!("Can't reach {}. Check your internet connection.", service.name),
        false => "The connection to the model dropped.".into(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_named_price_of_nothing_is_no_price() {
        assert_eq!(super::price(Some(0.0), 0.02), 0.02);
        assert_eq!(super::price(Some(0.01), 0.02), 0.01);
        assert_eq!((super::price(None, 0.02), super::price(Some(0.0), 0.0)), (0.02, 0.0));
    }

    #[test]
    fn pro_refusals_are_final_and_readable() {
        let limit = serde_json::json!({"code":"limit_5h","message":"You've reached this plan's 5-hour AI limit. It frees up at 2026-12-28T17:00:00.000Z.","reset_at":"2026-12-28T17:00:00.000Z"});
        let f = super::pro_failure(&limit).unwrap();
        assert!(!f.retry && f.quirk.is_none());
        assert!(f.text.contains("5-hour AI limit") && !f.text.contains("17:00:00.000Z"));
        // A limit without a sentence still says when it frees up.
        let bare = super::pro_failure(&serde_json::json!({"code":"limit_week","reset_at":"2027-01-02T00:00:00Z"})).unwrap();
        assert!(bare.text.contains("weekly") == false && bare.text.contains("frees up at ") && !bare.text.contains("2027-01-02T"));
        let paused = super::pro_failure(&serde_json::json!({"code":"subscription_paused"})).unwrap();
        assert_eq!(paused.text, format!("Your {} subscription is paused. Check billing in Settings.", crate::services::pro_name()));
        let out = super::pro_failure(&serde_json::json!({"code":"bad_device_token"})).unwrap();
        assert!(out.text.contains("signed out"));
        let busy = super::pro_failure(&serde_json::json!({"code":"plan_concurrency_limit","message":"This plan runs 2 requests at once. Wait for one to finish or upgrade."})).unwrap();
        assert!(busy.text.contains("2 requests at once") && !busy.retry);
        // Other errors keep the usual handling.
        assert!(super::pro_failure(&serde_json::json!({"code":"invalid_request"})).is_none());
        assert!(super::pro_failure(&serde_json::json!("plain")).is_none());
    }
}
