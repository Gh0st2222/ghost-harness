//! The models of every connected service, with prices and context sizes, read live and cached for offline starts.

use crate::config::{write_atomic, Settings};
use crate::history::Usage;
use crate::provider::sign;
use crate::services::{self, Api, Service};
use crate::util::home;
use chrono::{Datelike, Timelike};
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;

/// Other prices from a certain length of the conversation on.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Tier {
    pub above: u64,
    pub price_in: f64,
    pub price_cached: f64,
    pub price_write: f64,
    pub price_out: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Model {
    /// "service:model"
    pub id: String,
    pub name: String,
    pub description: String,
    pub context: u64,
    pub output: u64,
    pub vision: bool,
    pub efforts: Vec<String>,
    pub price_in: f64,
    pub price_cached: f64,
    /// For what is put into the cache, if that costs extra.
    pub price_write: f64,
    pub price_out: f64,
    pub tiers: Vec<Tier>,
    /// The prices are known.
    pub priced: bool,
    /// Usage included per month on the Go plan, in dollars.
    pub included: f64,
    /// Raw price multipliers, checked against the clock.
    pub multipliers: Value,
    pub featured: bool,
    pub api: Api,
    /// The address, if this model has another one than its service.
    pub url: String,
    /// Wants its earlier thoughts back, as `reasoning_content`.
    pub echo: bool,
    /// Thinks up to a number of tokens instead of in levels.
    pub budget: bool,
}

const LEVELS: [&str; 6] = ["minimal", "low", "medium", "high", "xhigh", "max"];

impl Model {
    /// A model of which only the name is known.
    pub fn unknown(id: &str, service: Option<&Service>) -> Self {
        let bare = id.split_once(':').map_or(id, |x| x.1);
        let deepseek = service.is_none_or(|s| s.opencode() || s.id == "deepseek") && bare.contains("flash");
        Self {
            id: id.into(),
            name: if bare == "deepseek-v4.1-flash" { "DeepSeek V4.1 Flash".into() } else { bare.into() },
            context: if deepseek { 1_000_000 } else { 128_000 },
            output: 32_000,
            vision: deepseek,
            efforts: if deepseek { ["low", "high", "max"].map(String::from).to_vec() } else { vec![] },
            price_in: if deepseek { 0.15 } else { 0.0 },
            price_cached: if deepseek { 0.003 } else { 0.0 },
            price_out: if deepseek { 0.6 } else { 0.0 },
            priced: deepseek,
            api: service.map(|s| s.api).unwrap_or_default(),
            // Small servers ignore the field if they don't need it.
            echo: service.is_none_or(|s| s.opencode() || s.id == "deepseek" || s.keyless),
            multipliers: Value::Null,
            ..Default::default()
        }
    }

    pub fn service(&self) -> &str {
        self.id.split_once(':').map_or("", |x| x.0)
    }

    /// Its name at the service.
    pub fn name_there(&self) -> &str {
        self.id.split_once(':').map_or(&self.id, |x| x.1)
    }

    pub fn claude(&self) -> bool {
        self.name_there().contains("claude")
    }

    pub fn base(&self, service: &Service) -> String {
        if self.url.is_empty() || std::env::var_os("GHOST_BASE_URL").is_some() { service.base() } else { self.url.trim_end_matches('/').into() }
    }

    /// The level this model has that is closest to the wanted one, the stronger of two.
    pub fn effort(&self, wanted: &str) -> Option<String> {
        let rank = |e: &str| LEVELS.iter().position(|l| *l == e);
        let want = rank(wanted).unwrap_or(3) as i32;
        self.efforts.iter().filter_map(|e| Some((rank(e)? as i32, e))).min_by_key(|(r, _)| ((r - want).abs(), -r)).map(|(_, e)| e.clone())
    }

    /// The price factor right now. DeepSeek charges double at busy hours.
    pub fn factor(&self) -> f64 {
        let now = chrono::Utc::now();
        let day = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"][now.weekday().num_days_from_monday() as usize];
        self.factor_at(day, &format!("{:02}:{:02}", now.hour(), now.minute()))
    }

    fn factor_at(&self, day: &str, time: &str) -> f64 {
        let list = self.multipliers.as_array().cloned().unwrap_or_default();
        list.iter()
            .filter(|m| {
                let when = &m["when"];
                let day_ok = when["utc_days"]["in"].as_array().is_none_or(|d| d.iter().any(|x| x == day));
                let within = |all: &Value| {
                    all.as_array().is_some_and(|c| {
                        c.iter().all(|c| {
                            let h = &c["utc_hours"];
                            h["gte"].as_str().is_none_or(|g| time >= g) && h["lt"].as_str().is_none_or(|l| time < l)
                        })
                    })
                };
                day_ok && when["any"].as_array().is_none_or(|a| a.iter().any(|x| within(&x["all"])))
            })
            .filter_map(|m| m["factor"].as_f64())
            .fold(1.0, f64::max)
    }

    pub fn cost(&self, u: &Usage) -> f64 {
        let t = self.tiers.iter().filter(|t| u.input > t.above).max_by_key(|t| t.above);
        let (new, cached, write, out) = t.map_or((self.price_in, self.price_cached, self.price_write, self.price_out), |t| (t.price_in, t.price_cached, t.price_write, t.price_out));
        let fresh = u.input.saturating_sub(u.cached + u.written) as f64;
        (fresh * new + u.cached as f64 * cached + u.written as f64 * if write > 0.0 { write } else { new } + u.output as f64 * out) / 1e6 * self.factor()
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

fn levels(v: &Value) -> Vec<String> {
    strings(v).into_iter().filter(|e| LEVELS.contains(&e.as_str())).collect()
}

/// OpenCode's list, which says everything itself, also in which format each model is asked.
fn opencode(list: &Value, service: &Service) -> Vec<Model> {
    let items = list["data"].as_array().cloned().unwrap_or_default();
    items
        .iter()
        .filter(|m| m["type"].as_str().unwrap_or("chat") == "chat" && m["capabilities"]["tools"]["supported"] != false)
        .filter_map(|m| {
            let speaks = |k: &str| !m["api"][k].is_null();
            let (api, key) = match () {
                _ if m["api"].is_null() || speaks("chat-completions") => (Api::Chat, "chat-completions"),
                _ if speaks("messages") => (Api::Messages, "messages"),
                _ if speaks("responses") => (Api::Responses, "responses"),
                _ => return None,
            };
            let id = m["id"].as_str().filter(|i| !i.is_empty())?;
            let base = Model::unknown(&format!("{}:{id}", service.id), Some(service));
            let cost = &m["cost"]["text"];
            let price = |v: &Value| v.as_f64();
            let effort = &m["capabilities"]["reasoning"]["effort"];
            Some(Model {
                name: m["name"].as_str().map_or(base.name, String::from),
                description: m["description"].as_str().unwrap_or("").into(),
                context: m["limit"]["context"].as_u64().unwrap_or(base.context),
                output: m["limit"]["output"].as_u64().unwrap_or(base.output),
                vision: m["modalities"]["input"].as_array().map_or(base.vision, |a| a.iter().any(|x| x.as_str().is_some_and(|s| s.starts_with("image")))),
                efforts: if effort.is_array() { levels(effort) } else { base.efforts },
                price_in: price(&cost["input"]["price"]).unwrap_or(base.price_in),
                price_cached: price(&cost["input"]["cache"]["read"]).unwrap_or(base.price_cached),
                price_write: price(&cost["input"]["cache"]["write"]).unwrap_or(0.0),
                price_out: price(&cost["output"]["price"]).unwrap_or(base.price_out),
                priced: true,
                included: m["go"]["monthly_usage"]["go"].as_f64().unwrap_or(0.0),
                multipliers: cost["multipliers"].clone(),
                featured: m["go"]["featured"].as_bool().unwrap_or(false),
                api,
                // The key goes there, so it has to be theirs.
                url: m["api"][key]["base_url"].as_str().filter(|u| u.starts_with("https://opencode.ai/")).unwrap_or("").into(),
                echo: api == Api::Chat,
                id: base.id,
                ..Default::default()
            })
        })
        .collect()
}

/// What models.dev knows about a model, added to what is known already.
fn describe(mut m: Model, d: &Value) -> Model {
    let n = |v: &Value| v.as_f64().unwrap_or(0.0);
    if let Some(name) = d["name"].as_str() {
        m.name = name.into();
    }
    m.description = d["description"].as_str().unwrap_or("").into();
    m.context = d["limit"]["context"].as_u64().filter(|c| *c > 0).unwrap_or(m.context);
    // Some count the answer apart from what may be sent.
    m.context = d["limit"]["input"].as_u64().filter(|c| *c > 0).map_or(m.context, |c| c.min(m.context));
    m.output = d["limit"]["output"].as_u64().filter(|c| *c > 0).unwrap_or(m.output);
    m.vision = strings(&d["modalities"]["input"]).iter().any(|x| x == "image");
    let how = d["reasoning_options"].as_array().map_or(&[][..], Vec::as_slice);
    m.efforts = how.iter().find(|o| o["type"] == "effort").map(|o| levels(&o["values"])).unwrap_or_default();
    if m.api == Api::Messages && m.efforts.is_empty() && how.iter().any(|o| o["type"] == "budget_tokens") {
        m.budget = true;
        m.efforts = ["low", "high", "max"].map(String::from).to_vec();
    }
    m.echo |= d["interleaved"]["field"] == "reasoning_content";
    let c = &d["cost"];
    m.priced = c["input"].is_number();
    (m.price_in, m.price_out, m.price_write) = (n(&c["input"]), n(&c["output"]), n(&c["cache_write"]));
    m.price_cached = c["cache_read"].as_f64().unwrap_or(m.price_in);
    let tier = |t: &Value| Tier { above: t["tier"]["size"].as_u64().unwrap_or(u64::MAX), price_in: n(&t["input"]), price_cached: t["cache_read"].as_f64().unwrap_or(n(&t["input"])), price_write: n(&t["cache_write"]), price_out: n(&t["output"]) };
    m.tiers = c["tiers"].as_array().into_iter().flatten().map(tier).collect();
    m
}

/// Details of models by service, newest first. Several megabytes, so what is needed of it is kept for a day.
async fn catalog(http: &reqwest::Client) -> HashMap<String, Vec<Value>> {
    let path = home().join("catalog.json");
    let read = || std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<HashMap<String, Vec<Value>>>(&b).ok());
    let fresh = std::fs::metadata(&path).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().unwrap_or_default() < Duration::from_secs(86_400));
    if let Some(c) = fresh.then(read).flatten() {
        return c;
    }
    let url = std::env::var("GHOST_BASE_URL").map_or("https://models.dev/api.json".into(), |t| format!("{t}/catalog.json"));
    let get = async { http.get(url).timeout(Duration::from_secs(40)).send().await?.error_for_status()?.json::<Value>().await };
    let Ok(all) = get.await else { return read().unwrap_or_default() };
    let mut out = HashMap::new();
    for s in services::known().filter(|s| !s.opencode()) {
        let mut list: Vec<Value> = all[&s.id]["models"].as_object().into_iter().flatten().filter(|(_, m)| m["tool_call"] == true && m["status"] != "deprecated").map(|(_, m)| {
            let keep = ["id", "name", "description", "release_date", "limit", "modalities", "reasoning_options", "interleaved", "cost"];
            Value::Object(keep.iter().map(|k| (k.to_string(), m[*k].clone())).filter(|(_, v)| !v.is_null()).collect())
        }).collect();
        list.sort_by(|a, b| b["release_date"].as_str().cmp(&a["release_date"].as_str()).then(a["id"].as_str().cmp(&b["id"].as_str())));
        out.insert(s.id, list);
    }
    let _ = std::fs::create_dir_all(home());
    let _ = write_atomic(&path, &serde_json::to_vec(&out).unwrap_or_default());
    out
}

/// The part of a name that is the same everywhere: "Qwen/Qwen3-Coder-30B" and "qwen3-coder:30b" are one model.
fn plain(id: &str) -> String {
    id.rsplit('/').next().unwrap_or(id).to_lowercase().replace([':', '.', '_', ' '], "-")
}

/// Names of models that do something else than write.
fn other_kind(id: &str) -> bool {
    let id = id.to_lowercase();
    ["embed", "whisper", "tts", "rerank", "moderation", "dall-e", "image", "transcribe", "stable-diffusion", "flux", "bge-", "guard"].iter().any(|w| id.contains(w))
}

async fn get(http: &reqwest::Client, service: &Service, key: Option<&str>, url: String) -> anyhow::Result<Value> {
    let res = sign(http.get(url), service, service.api, key).timeout(Duration::from_secs(12)).send().await?;
    anyhow::ensure!(res.status().is_success(), "{} answered with {}", service.name, res.status());
    Ok(res.json().await?)
}

/// What a server on this computer says about its models, which knows better than any list.
async fn local(http: &reqwest::Client, service: &Service, m: Model) -> Model {
    let root = service.base().trim_end_matches("/v1").to_string();
    let mut m = m;
    if service.id == "ollama" {
        let show = http.post(format!("{root}/api/show")).json(&json!({"model": m.name_there()})).timeout(Duration::from_secs(5)).send();
        let Ok(Ok(v)) = async { Ok::<_, reqwest::Error>(show.await?.json::<Value>().await) }.await else { return m };
        let can = strings(&v["capabilities"]);
        if !can.is_empty() {
            m.vision = can.iter().any(|c| c == "vision");
            m.efforts = if can.iter().any(|c| c == "thinking") { m.efforts } else { vec![] };
            // Without tools it can do nothing here.
            m.featured = can.iter().any(|c| c == "tools");
        }
        if let Some(c) = v["model_info"].as_object().and_then(|i| i.iter().find(|(k, _)| k.ends_with(".context_length"))).and_then(|(_, v)| v.as_u64()) {
            m.context = c;
        }
    }
    m
}

async fn of_service(http: &reqwest::Client, s: &Settings, service: &Service, catalog: &HashMap<String, Vec<Value>>) -> Vec<Model> {
    let cache = home().join("models").join(format!("{}.json", service.id));
    let key = s.key(service);
    let url = match service.id.as_str() {
        // The list of the plan is public and says more than the one behind the key.
        "go" => "https://opencode.ai/zen/go/v1/models".into(),
        "anthropic" => format!("{}/models?limit=1000", service.base()),
        _ => format!("{}/models", service.base()),
    };
    // Asked without the key, so a list is there before one was entered.
    let live = get(http, service, key.as_deref().filter(|_| service.id != "go"), url).await;
    let mut out: Vec<Model> = vec![];
    if service.opencode() {
        out = live.as_ref().map(|l| opencode(l, service)).unwrap_or_default();
    } else if let Ok(live) = &live {
        let make = |id: &str| Model::unknown(&format!("{}:{id}", service.id), Some(service));
        // Most say "data". Together sends the bare list.
        let list = live["data"].as_array().or(live["models"].as_array()).or(live.as_array()).cloned().unwrap_or_default();
        let ids: Vec<(String, &Value)> = list.iter().filter_map(|m| Some((m["id"].as_str().or(m["name"].as_str())?.trim_start_matches("models/").to_string(), m))).collect();
        match catalog.get(&service.id).filter(|c| !c.is_empty() && !service.keyless) {
            Some(known) => {
                out = known.iter().filter(|k| ids.iter().any(|(id, _)| k["id"] == id.as_str())).map(|k| describe(make(k["id"].as_str().unwrap_or("")), k)).collect();
                // Newer than the list of details.
                if service.id == "anthropic" {
                    let new = ids.iter().filter(|(id, _)| !out.iter().any(|m| m.name_there() == id) && id.contains("claude")).map(|(id, v)| {
                        let mut m = make(id);
                        m.name = v["display_name"].as_str().unwrap_or(id).into();
                        m.context = v["max_input_tokens"].as_u64().unwrap_or(200_000);
                        m.output = v["max_tokens"].as_u64().unwrap_or(m.output);
                        m.vision = true;
                        m
                    });
                    out.extend(new.collect::<Vec<_>>());
                }
            }
            None => {
                for (id, v) in ids.iter().filter(|(id, _)| !other_kind(id)).take(400) {
                    let same = catalog.values().flatten().find(|k| plain(k["id"].as_str().unwrap_or("")) == plain(id));
                    let mut m = same.map_or(make(id), |k| Model { name: id.clone(), priced: false, price_in: 0.0, price_out: 0.0, price_cached: 0.0, price_write: 0.0, tiers: vec![], ..describe(make(id), k) });
                    m.context = ["max_model_len", "context_length", "loaded_context_length", "max_context_length"].iter().find_map(|k| v[*k].as_u64()).or(v["meta"]["n_ctx"].as_u64()).unwrap_or(m.context);
                    m.featured = true;
                    out.push(m);
                }
                if service.keyless {
                    out = join_all(out.into_iter().map(|m| local(http, service, m))).await;
                }
            }
        }
        // A short choice. The rest is found by searching.
        let few = out.len() <= 12;
        for (i, m) in out.iter_mut().enumerate() {
            m.featured = if service.keyless { m.featured } else { few || i < 8 };
        }
    }
    if out.is_empty() {
        return std::fs::read(&cache).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    }
    let _ = std::fs::create_dir_all(home().join("models"));
    let _ = write_atomic(&cache, &serde_json::to_vec(&out).unwrap_or_default());
    out
}

pub async fn load(http: &reqwest::Client, s: &Settings) -> Vec<Model> {
    let services: Vec<Service> = s.connected.iter().filter_map(|id| s.service(id)).collect();
    let catalog = if services.iter().any(|s| !s.opencode()) { catalog(http).await } else { Default::default() };
    let mut out: Vec<Model> = join_all(services.iter().map(|x| of_service(http, s, x, &catalog))).await.into_iter().flatten().collect();
    // The chosen model is always there, also when its service can't be asked.
    if !out.iter().any(|m| m.id == s.model) {
        out.insert(0, s.unknown(&s.model));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_hours_double_the_price() {
        let go = services::find("go").unwrap();
        let m = opencode(&json!({"data":[{"id":"deepseek-v4.1-flash","type":"chat","cost":{"text":{"input":{"price":0.15,"cache":{"read":0.003}},"output":{"price":0.6},
            "multipliers":[{"when":{"utc_days":{"in":["mon","tue"]},"any":[{"all":[{"utc_hours":{"gte":"01:00"}},{"utc_hours":{"lt":"04:00"}}]},{"all":[{"utc_hours":{"gte":"06:00"}},{"utc_hours":{"lt":"10:00"}}]}]},"factor":2}]}}},
            {"id":"claude-haiku-5-5","type":"chat","api":{"messages":{"base_url":"https://opencode.ai/inference/go/anthropic/v1"}},"capabilities":{"tools":{"supported":true}}},
            {"id":"gemini","type":"chat","api":{"interactions":{}}}, {"id":"picture","type":"image"}]}), &go);
        assert_eq!(m[0].factor_at("mon", "02:30"), 2.0);
        assert_eq!(m[0].factor_at("mon", "05:00"), 1.0);
        assert_eq!(m[0].factor_at("sat", "02:30"), 1.0);
        assert_eq!((m.len(), m[1].id.as_str(), m[1].api), (2, "go:claude-haiku-5-5", Api::Messages));
        assert_eq!((m[0].echo, m[1].echo, m[1].url.as_str()), (true, false, "https://opencode.ai/inference/go/anthropic/v1"));
    }

    #[test]
    fn long_conversations_and_the_cache_have_their_price() {
        let m = describe(Model { api: Api::Messages, ..Default::default() }, &json!({"name": "H", "reasoning_options": [{"type": "toggle"}, {"type": "budget_tokens", "min": 1024}], "limit": {"context": 200000, "output": 64000},
            "cost": {"input": 1, "output": 5, "cache_read": 0.1, "cache_write": 1.25, "tiers": [{"input": 2, "output": 10, "cache_read": 0.2, "cache_write": 2.5, "tier": {"type": "context", "size": 100000}}]}}));
        assert!(m.budget && m.priced);
        let cost = |input, cached, written, output| (m.cost(&Usage { input, cached, written, output, ..Default::default() }) * 1e6).round();
        assert_eq!(cost(10_000, 6_000, 2_000, 100), 2_000.0 + 600.0 + 2_500.0 + 500.0);
        assert_eq!(cost(200_000, 0, 0, 0), 400_000.0);
    }

    #[test]
    fn the_nearest_level_is_used() {
        let m = |l: &[&str]| Model { efforts: l.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        assert_eq!(m(&["low", "medium", "high"]).effort("max").as_deref(), Some("high"));
        assert_eq!(m(&["low", "high", "max"]).effort("medium").as_deref(), Some("high"));
        assert_eq!(m(&["high"]).effort("low").as_deref(), Some("high"));
        assert_eq!(m(&[]).effort("low"), None);
    }
}
