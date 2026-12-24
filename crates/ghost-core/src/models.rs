//! The model list, prices and context sizes, read live and cached for offline starts.

use crate::config::{write_atomic, Settings};
use crate::history::Usage;
use crate::util::home;
use chrono::{Datelike, Timelike};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub description: String,
    pub context: u64,
    pub output: u64,
    pub vision: bool,
    pub efforts: Vec<String>,
    pub price_in: f64,
    pub price_cached: f64,
    pub price_out: f64,
    /// Usage included per month on the Go plan, in dollars.
    pub included: f64,
    /// Raw price multipliers, checked against the clock.
    #[serde(default)]
    pub multipliers: Value,
    pub featured: bool,
}

impl Model {
    pub fn fallback(id: &str) -> Self {
        let flash = id.contains("flash");
        Self {
            id: id.into(),
            name: if id == "deepseek-v4.1-flash" { "DeepSeek V4.1 Flash".into() } else { id.into() },
            context: if flash { 1_000_000 } else { 128_000 },
            output: 32_000,
            vision: flash,
            efforts: ["low", "high", "max"].map(String::from).to_vec(),
            price_in: if flash { 0.15 } else { 0.0 },
            price_cached: if flash { 0.003 } else { 0.0 },
            price_out: if flash { 0.6 } else { 0.0 },
            ..Default::default()
        }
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
        let fresh = u.input.saturating_sub(u.cached) as f64;
        (fresh * self.price_in + u.cached as f64 * self.price_cached + u.output as f64 * self.price_out) / 1e6 * self.factor()
    }
}

fn parse(list: &Value) -> Vec<Model> {
    let items = list["data"].as_array().cloned().unwrap_or_default();
    items
        .iter()
        .filter(|m| m["type"].as_str().unwrap_or("chat") == "chat")
        // Only models that speak the API this harness uses.
        .filter(|m| m["api"].is_null() || !m["api"]["chat-completions"].is_null())
        .map(|m| {
            let base = Model::fallback(m["id"].as_str().unwrap_or(""));
            let cost = &m["cost"]["text"];
            Model {
                name: m["name"].as_str().map(String::from).unwrap_or(base.name),
                description: m["description"].as_str().unwrap_or("").into(),
                context: m["limit"]["context"].as_u64().unwrap_or(base.context),
                output: m["limit"]["output"].as_u64().unwrap_or(base.output),
                vision: m["modalities"]["input"].as_array().map_or(base.vision, |a| a.iter().any(|x| x.as_str().is_some_and(|s| s.starts_with("image")))),
                efforts: m["capabilities"]["reasoning"]["effort"]
                    .as_array()
                    .map_or(base.efforts, |a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()),
                price_in: cost["input"]["price"].as_f64().unwrap_or(base.price_in),
                price_cached: cost["input"]["cache"]["read"].as_f64().unwrap_or(base.price_cached),
                price_out: cost["output"]["price"].as_f64().unwrap_or(base.price_out),
                included: m["go"]["monthly_usage"]["go"].as_f64().unwrap_or(0.0),
                multipliers: cost["multipliers"].clone(),
                featured: m["go"]["featured"].as_bool().unwrap_or(false),
                id: base.id,
            }
        })
        .filter(|m| !m.id.is_empty())
        .collect()
}

pub async fn load(http: &reqwest::Client, s: &Settings) -> Vec<Model> {
    let cache = home().join(format!("models-{}.json", s.provider));
    let mut req = http.get(format!("{}/models", if s.provider == "go" { "https://opencode.ai/zen/go/v1".into() } else { s.base_url() }));
    if let Some(key) = s.key().filter(|_| s.provider != "go") {
        req = req.bearer_auth(key);
    }
    if let Ok(res) = req.timeout(std::time::Duration::from_secs(12)).send().await {
        if let Ok(list) = res.json::<Value>().await {
            let models = parse(&list);
            if !models.is_empty() {
                let _ = std::fs::create_dir_all(home());
                let _ = write_atomic(&cache, &serde_json::to_vec(&models).unwrap_or_default());
                return models;
            }
        }
    }
    std::fs::read(&cache).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| vec![Model::fallback(&s.model)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_hours_double_the_price() {
        let m = parse(&serde_json::json!({"data":[{"id":"deepseek-v4.1-flash","type":"chat","cost":{"text":{"input":{"price":0.15,"cache":{"read":0.003}},"output":{"price":0.6},
            "multipliers":[{"when":{"utc_days":{"in":["mon","tue"]},"any":[{"all":[{"utc_hours":{"gte":"01:00"}},{"utc_hours":{"lt":"04:00"}}]},{"all":[{"utc_hours":{"gte":"06:00"}},{"utc_hours":{"lt":"10:00"}}]}]},"factor":2}]}}}]}));
        assert_eq!(m[0].factor_at("mon", "02:30"), 2.0);
        assert_eq!(m[0].factor_at("mon", "05:00"), 1.0);
        assert_eq!(m[0].factor_at("sat", "02:30"), 1.0);
    }
}
