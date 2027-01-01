//! The Pro subscription service: linking this computer to a plan in the browser, pairing another computer,
//! the plan's limits and the per-call receipt the gateway sends back.

use crate::util::home;
use anyhow::anyhow;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

/// Address of the Pro gateway. `GHOST_PRO_URL` overrides it (tests, a local gateway).
pub const PRO_URL: &str = "https://pro.gh0sting.dev";

/// The gateway's base address, without a trailing slash. Empty means the placeholder is still there.
pub fn base() -> String {
    let raw = std::env::var("GHOST_PRO_URL").unwrap_or_else(|_| PRO_URL.into());
    raw.trim().trim_end_matches('/').to_string()
}

/// True while the address is still the placeholder, so the interface can say Pro is not set up yet.
pub fn unconfigured() -> bool {
    base() == PRO_URL
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct DeviceStart {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub interval: u64,
    pub expires_in: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct PairStart {
    pub pair_code: String,
    pub expires_in: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ProLimits {
    pub five_hour_usd: f64,
    pub week_usd: f64,
    pub month_usd: f64,
    pub max_parallel: u32,
    pub max_repos: Option<u32>,
    pub devices: u32,
}

/// The plan as the gateway reports it. Not a secret: kept in `pro.json` so the interface can show the last known state offline.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ProMe {
    pub product: String,
    pub tier_key: String,
    pub tier_name: String,
    pub status: String,
    pub commercial_licence: bool,
    pub allowance_usd: f64,
    pub used_period_usd: f64,
    pub used_week_usd: f64,
    pub used_5h_usd: f64,
    pub limits: ProLimits,
    pub period_start: String,
    pub period_end: String,
    pub cancel_at_period_end: bool,
    pub remaining_usd: f64,
    pub portal_url: String,
    pub upgrade_url: String,
    /// When this copy was last confirmed with the gateway, in ms. Local only.
    #[serde(skip)]
    pub checked_ms: i64,
}

impl ProMe {
    /// Whether the plan may use AI right now (active, or canceled but still inside the paid period).
    pub fn usable(&self) -> bool {
        self.status == "active" || (self.status == "canceled" && !self.expired())
    }

    fn expired(&self) -> bool {
        chrono::DateTime::parse_from_rfc3339(&self.period_end).map(|t| t.timestamp_millis() <= now_ms()).unwrap_or(false)
    }

    /// Applies a receipt for one call, so the interface is current without asking the gateway.
    pub fn note_use(&mut self, u: &ProUse) {
        self.used_period_usd = u.used_period_usd;
        self.used_week_usd = u.used_week_usd;
        self.used_5h_usd = u.used_5h_usd;
        self.remaining_usd = u.remaining_usd;
        self.checked_ms = now_ms();
    }
}

/// What one reply cost, as injected by the gateway into the stream (`ghost_usage`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ProUse {
    pub cost_usd: f64,
    pub used_period_usd: f64,
    pub used_week_usd: f64,
    pub used_5h_usd: f64,
    pub remaining_usd: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Poll {
    Pending { interval: u64 },
    Token { token: String, tier_key: String },
}

/// One plan as the in-app plans dialog shows it (`GET /api/plans`). Prices and limits are public.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Plan {
    pub key: String,
    pub name: String,
    pub price_usd: f64,
    pub popular: bool,
    pub tagline: String,
    /// What a month of the plan's AI is worth at list prices — the approximate "about $110+" shown with the plan.
    pub worth_usd: f64,
    pub max_parallel: u32,
    pub max_repos: Option<u32>,
    pub devices: u32,
}

/// The plans of this app's product, in order from Starter to Max X2.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct PlanList {
    pub product: String,
    pub pro_name: String,
    pub currency: String,
    pub interval: String,
    pub tiers: Vec<Plan>,
    pub total_models: Option<u32>,
    pub no_refund: String,
}

/// An error the gateway named, with the code the interface and the provider layer act on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProError {
    pub code: String,
    pub message: String,
    pub reset_at: Option<String>,
    pub upgrade_url: Option<String>,
}

impl ProError {
    /// A sentence a person can act on, for the codes the gateway uses.
    pub fn friendly(&self) -> String {
        let pro = crate::services::pro_name();
        match self.code.as_str() {
            "expired" => "This code has expired. Start again to get a new one.".into(),
            "invalid" | "invalid_code" => "That code is not right. Check it and try again.".into(),
            "device_limit_reached" => format!("Your plan already uses all of its computers. Disconnect one you no longer use, or upgrade {pro}."),
            "subscription_paused" => format!("Your {pro} subscription is paused. Check billing in Settings."),
            "bad_device_token" => format!("{pro} was signed out. Reconnect it in Settings."),
            "auth_unavailable" => "This sign-in method isn't set up on the gateway right now. Try the other one.".into(),
            "bad_account_token" => "Your account session has ended. Sign in again.".into(),
            "bad_github_token" => "GitHub did not accept that sign-in. Sign in to GitHub again, then try once more.".into(),
            "device_limit" => format!("Your plan already uses all of its computers. Disconnect one you no longer use, or upgrade {pro}."),
            "no_plan" => format!("No active {pro} plan is linked to this account yet."),
            "checkout_unavailable" => "Checkout is not available right now. Please try again in a moment.".into(),
            "plan_concurrency_limit" => self.message.clone(),
            "limit_5h" | "limit_week" | "limit_month" => crate::util::local_times(&self.message),
            _ if !self.message.is_empty() => self.message.clone(),
            other => format!("{pro} answered: {other}"),
        }
    }
}

impl std::fmt::Display for ProError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.friendly())
    }
}

impl std::error::Error for ProError {}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn clip(text: &str, max: usize) -> String {
    let t = text.trim();
    if t.chars().count() <= max {
        return t.into();
    }
    t.chars().take(max).collect::<String>() + "…"
}

// ---- parsing (pure, unit tested)

/// Reads the gateway's error body, in either the OpenAI envelope or a bare `{"error":"code"}`.
pub fn parse_error(status: u16, body: &str) -> ProError {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    if let Some(e) = v["error"].as_object() {
        if let Some(code) = e.get("code").and_then(Value::as_str) {
            return ProError {
                code: code.into(),
                message: e.get("message").and_then(Value::as_str).unwrap_or("").into(),
                reset_at: e.get("reset_at").and_then(Value::as_str).map(String::from),
                upgrade_url: e.get("upgrade_url").and_then(Value::as_str).map(String::from),
            };
        }
    }
    if let Some(code) = v["error"].as_str() {
        return ProError { code: code.into(), ..Default::default() };
    }
    ProError { code: format!("http_{status}"), message: if body.trim().is_empty() { format!("The server answered HTTP {status}.") } else { clip(body, 200) }, ..Default::default() }
}

pub fn parse_poll(status: u16, body: &str) -> Result<Poll, ProError> {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    match status {
        200 => match v["device_token"].as_str() {
            Some(token) if !token.is_empty() => Ok(Poll::Token { token: token.into(), tier_key: v["tier_key"].as_str().unwrap_or("").into() }),
            _ => Err(ProError { code: "invalid".into(), message: "The server sent no token.".into(), ..Default::default() }),
        },
        202 => Ok(Poll::Pending { interval: 5 }),
        429 => Ok(Poll::Pending { interval: v["interval"].as_u64().unwrap_or(10).max(5) }),
        _ => Err(parse_error(status, body)),
    }
}

pub fn parse_me(v: Value) -> anyhow::Result<ProMe> {
    let mut me: ProMe = serde_json::from_value(v).map_err(|e| anyhow!("The plan status could not be read: {e}"))?;
    me.checked_ms = now_ms();
    Ok(me)
}

// ---- the saved copy for offline display

pub fn saved_path() -> std::path::PathBuf {
    home().join("pro.json")
}

pub fn load_saved() -> Option<ProMe> {
    let raw = std::fs::read(saved_path()).ok()?;
    let mut me: ProMe = serde_json::from_slice(&raw).ok()?;
    me.checked_ms = 0;
    Some(me)
}

pub fn save_saved(me: Option<&ProMe>) {
    let path = saved_path();
    let _ = std::fs::create_dir_all(home());
    match me {
        Some(m) => {
            let _ = crate::config::write_atomic(&path, &serde_json::to_vec(m).unwrap_or_default());
        }
        None => {
            let _ = std::fs::remove_file(&path);
        }
    }
}

// ---- HTTP

async fn call(http: &reqwest::Client, method: reqwest::Method, path: &str, bearer: Option<&str>, body: Option<&Value>) -> anyhow::Result<(u16, String)> {
    let url = format!("{}{}", base(), path);
    let mut req = http
        .request(method, &url)
        .timeout(Duration::from_secs(25))
        .header("accept", "application/json")
        .header("user-agent", concat!("ghost-core/", env!("CARGO_PKG_VERSION")));
    if let Some(t) = bearer {
        req = req.bearer_auth(t);
    }
    if let Some(b) = body {
        req = req.json(b);
    }
    let res = req.send().await.map_err(|e| anyhow!("Can't reach {} at {}. Check your internet connection. ({e})", crate::services::pro_name(), base()))?;
    let status = res.status().as_u16();
    let text = res.text().await.unwrap_or_default();
    Ok((status, text))
}

fn failed(status: u16, body: &str) -> ProError {
    parse_error(status, body)
}

pub async fn device_start(http: &reqwest::Client, product: &str, device_name: &str) -> anyhow::Result<DeviceStart> {
    let body = serde_json::json!({"product": product, "device_name": device_name});
    let (status, text) = call(http, reqwest::Method::POST, "/api/device/start", None, Some(&body)).await?;
    if status != 201 && status != 200 {
        return Err(failed(status, &text).into());
    }
    serde_json::from_str::<DeviceStart>(&text).map_err(|e| anyhow!("The server answered something unexpected: {e}"))
}

pub async fn device_poll(http: &reqwest::Client, device_code: &str) -> Result<Poll, ProError> {
    let body = serde_json::json!({"device_code": device_code});
    let (status, text) = call(http, reqwest::Method::POST, "/api/device/token", None, Some(&body)).await.map_err(|e| ProError { code: "network".into(), message: e.to_string(), ..Default::default() })?;
    parse_poll(status, &text)
}

pub async fn pair_start(http: &reqwest::Client, token: &str) -> anyhow::Result<PairStart> {
    let (status, text) = call(http, reqwest::Method::POST, "/api/pair/start", Some(token), None).await?;
    if status != 200 {
        return Err(failed(status, &text).into());
    }
    serde_json::from_str::<PairStart>(&text).map_err(|e| anyhow!("The server answered something unexpected: {e}"))
}

pub async fn pair_redeem(http: &reqwest::Client, code: &str, device_name: &str) -> anyhow::Result<String> {
    let body = serde_json::json!({"pair_code": code, "device_name": device_name});
    let (status, text) = call(http, reqwest::Method::POST, "/api/pair/redeem", None, Some(&body)).await?;
    if status != 200 {
        return Err(failed(status, &text).into());
    }
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    v["device_token"].as_str().filter(|t| !t.is_empty()).map(String::from).ok_or_else(|| anyhow!("The server sent no token."))
}

pub async fn me(http: &reqwest::Client, token: &str) -> anyhow::Result<ProMe> {
    let (status, text) = call(http, reqwest::Method::GET, "/v1/me", Some(token), None).await?;
    if status != 200 {
        return Err(failed(status, &text).into());
    }
    let v: Value = serde_json::from_str(&text).map_err(|e| anyhow!("The plan status could not be read: {e}"))?;
    parse_me(v)
}

/// The plans of this app's product, for the in-app plans dialog. No token is needed: prices and limits are public.
pub async fn plans(http: &reqwest::Client) -> anyhow::Result<PlanList> {
    let url = format!("{}/api/plans?product={}", base(), crate::PRODUCT);
    let res = http
        .get(&url)
        .timeout(Duration::from_secs(15))
        .header("accept", "application/json")
        .header("user-agent", concat!("ghost-core/", env!("CARGO_PKG_VERSION")))
        .send()
        .await
        .map_err(|e| anyhow!("Can't reach {} at {}. Check your internet connection. ({e})", crate::services::pro_name(), base()))?;
    let status = res.status().as_u16();
    let text = res.text().await.unwrap_or_default();
    if status != 200 {
        return Err(failed(status, &text).into());
    }
    let list: PlanList = serde_json::from_str(&text).map_err(|e| anyhow!("The plans could not be read: {e}"))?;
    anyhow::ensure!(!list.tiers.is_empty(), "The server sent no plans.");
    Ok(list)
}

pub async fn portal(http: &reqwest::Client, token: &str, tier: Option<&str>) -> anyhow::Result<String> {
    // Naming a plan tells the portal which change the customer picked: Stripe pre-selects it (a confirmation page for an
    // upgrade, the plan list for a downgrade); Whop opens the membership's manage page.
    let body = tier.map(|t| serde_json::json!({ "tier": t }));
    let (status, text) = call(http, reqwest::Method::POST, "/v1/me/portal", Some(token), body.as_ref()).await?;
    if status != 200 {
        return Err(failed(status, &text).into());
    }
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    v["url"].as_str().filter(|u| !u.is_empty()).map(String::from).ok_or_else(|| anyhow!("The server sent no billing portal address."))
}

pub async fn revoke(http: &reqwest::Client, token: &str) -> anyhow::Result<()> {
    let (status, text) = call(http, reqwest::Method::POST, "/v1/me/revoke", Some(token), None).await?;
    if status != 200 && status != 401 {
        return Err(failed(status, &text).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_plan_is_read_from_the_gateway_json() {
        let me = parse_me(json!({
            "product": "ghost", "tier_key": "pro", "tier_name": "Pro", "status": "active", "commercial_licence": true,
            "allowance_usd": 30.0, "used_period_usd": 7.42, "used_week_usd": 5.10, "used_5h_usd": 0.84,
            "limits": {"five_hour_usd": 3.0, "week_usd": 15.0, "month_usd": 30.0, "max_parallel": 2, "max_repos": null, "devices": 2},
            "period_start": "2026-12-28T10:00:00.000Z", "period_end": "2099-01-28T10:00:00.000Z", "cancel_at_period_end": false,
            "remaining_usd": 22.58, "portal_url": "https://billing.example/p", "upgrade_url": "https://pro.example/#ghost"
        }))
        .unwrap();
        assert_eq!((me.tier_key.as_str(), me.tier_name.as_str(), me.status.as_str()), ("pro", "Pro", "active"));
        assert_eq!((me.allowance_usd, me.used_period_usd, me.remaining_usd), (30.0, 7.42, 22.58));
        assert_eq!(me.limits, ProLimits { five_hour_usd: 3.0, week_usd: 15.0, month_usd: 30.0, max_parallel: 2, max_repos: None, devices: 2 });
        assert!(me.usable() && !me.cancel_at_period_end && me.checked_ms > 0);
        assert_eq!(me.portal_url, "https://billing.example/p");
    }

    #[test]
    fn missing_fields_take_their_defaults_and_a_paused_plan_is_not_usable() {
        let me = parse_me(json!({"status": "past_due", "tier_key": "starter"})).unwrap();
        assert!(!me.usable());
        assert_eq!(me.limits.max_parallel, 0);
        assert!(parse_me(json!("not an object")).is_err());
        // Canceled but inside the paid period: still usable. After the period: not.
        let until = parse_me(json!({"status": "canceled", "period_end": "2099-01-01T00:00:00Z"})).unwrap();
        assert!(until.usable());
        let over = parse_me(json!({"status": "canceled", "period_end": "2020-01-01T00:00:00Z"})).unwrap();
        assert!(!over.usable());
        let active_canceling = parse_me(json!({"status": "active", "cancel_at_period_end": true, "period_end": "2099-01-01T00:00:00Z"})).unwrap();
        assert!(active_canceling.usable());
    }

    #[test]
    fn a_receipt_updates_the_plan() {
        let mut me = parse_me(json!({"status": "active", "allowance_usd": 30.0, "used_period_usd": 0.0, "remaining_usd": 30.0})).unwrap();
        me.note_use(&ProUse { cost_usd: 0.0014, used_period_usd: 0.0014, used_week_usd: 0.0014, used_5h_usd: 0.0014, remaining_usd: 29.9986 });
        assert_eq!((me.used_period_usd, me.used_5h_usd, me.remaining_usd), (0.0014, 0.0014, 29.9986));
    }

    #[test]
    fn device_poll_answers_pending_token_and_errors() {
        assert_eq!(parse_poll(202, r#"{"status":"pending"}"#), Ok(Poll::Pending { interval: 5 }));
        assert_eq!(parse_poll(429, r#"{"error":"slow_down","interval":12}"#), Ok(Poll::Pending { interval: 12 }));
        assert_eq!(
            parse_poll(200, r#"{"device_token":"ghp_abc","product":"ghost","tier_key":"pro"}"#),
            Ok(Poll::Token { token: "ghp_abc".into(), tier_key: "pro".into() })
        );
        let expired = parse_poll(400, r#"{"error":"expired"}"#).unwrap_err();
        assert_eq!(expired.code, "expired");
        assert!(expired.friendly().contains("expired"));
        let invalid = parse_poll(400, r#"{"error":"invalid"}"#).unwrap_err();
        assert_eq!(invalid.friendly(), "That code is not right. Check it and try again.");
        let limited = parse_poll(409, r#"{"error":"device_limit_reached"}"#).unwrap_err();
        assert!(limited.friendly().contains("all of its computers"));
    }

    #[test]
    fn plans_keep_tiers_prices_and_limits() {
        let list: PlanList = serde_json::from_str(r#"{"product":"ghost","pro_name":"Ghost Pro","currency":"usd","interval":"month","total_models":1,"no_refund":"All payments are non-refundable.","tiers":[{"key":"starter","name":"Starter","price_usd":20,"popular":false,"tagline":"For evenings and side projects.","worth_usd":110,"max_parallel":1,"max_repos":null,"devices":1},{"key":"pro","name":"Pro","price_usd":50,"popular":true,"tagline":"For every day.","worth_usd":290,"max_parallel":2,"max_repos":null,"devices":2}]}"#).unwrap();
        assert_eq!((list.product.as_str(), list.total_models), ("ghost", Some(1)));
        assert_eq!(list.tiers.len(), 2);
        let pro = &list.tiers[1];
        assert_eq!((pro.key.as_str(), pro.name.as_str(), pro.price_usd, pro.popular, pro.max_parallel, pro.devices), ("pro", "Pro", 50.0, true, 2, 2));
        assert_eq!((pro.tagline.as_str(), pro.max_repos, list.tiers[0].max_repos), ("For every day.", None, None));
        assert_eq!((pro.worth_usd, list.tiers[0].worth_usd), (290.0, 110.0));
    }

    #[test]
    fn error_envelopes_keep_code_message_reset_and_upgrade() {
        let e = parse_error(402, r#"{"error":{"code":"limit_5h","message":"You've reached this plan's 5-hour AI limit. It frees up at 2026-12-28T17:00:00.000Z.","type":"insufficient_quota","reset_at":"2026-12-28T17:00:00.000Z","upgrade_url":"https://pro.example/#ghost"}}"#);
        assert_eq!(e.code, "limit_5h");
        assert_eq!(e.reset_at.as_deref(), Some("2026-12-28T17:00:00.000Z"));
        assert_eq!(e.upgrade_url.as_deref(), Some("https://pro.example/#ghost"));
        assert!(e.friendly().contains("5-hour AI limit"));
        let paused = parse_error(402, r#"{"error":{"code":"subscription_paused","message":"Your subscription is paused."}}"#);
        assert!(paused.friendly().contains("subscription is paused"));
        let plain = parse_error(502, "Bad gateway");
        assert_eq!((plain.code.as_str(), plain.message.as_str()), ("http_502", "Bad gateway"));
        let other = parse_error(400, "");
        assert_eq!((other.code.as_str(), other.message.as_str()), ("http_400", "The server answered HTTP 400."));
    }

    #[test]
    fn the_saved_copy_round_trips_and_can_be_cleared() {
        // Uses the same path as the app, so this only checks serialization, not the file (the file may hold a real plan).
        let mut me = ProMe { product: "ghost".into(), tier_key: "max".into(), tier_name: "Max".into(), status: "active".into(), allowance_usd: 60.0, remaining_usd: 55.0, checked_ms: 123, ..Default::default() };
        let text = serde_json::to_string(&me).unwrap();
        me.checked_ms = 0;
        let back: ProMe = serde_json::from_str(&text).unwrap();
        assert_eq!(back, me);
    }
}
