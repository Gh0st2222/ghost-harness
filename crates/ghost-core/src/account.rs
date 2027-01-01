//! The Pro account: "Continue with Google" / "Continue with GitHub" through the gateway, the account session
//! (a `ghs_…` token kept in Windows Credential Manager) and the plans linked to the account.
//!
//! The app asks the gateway for a one-time sign-in code, opens the returned address in the browser, and polls
//! until the browser part is done. From then on the account session token reads the account and its plans, buys a
//! plan for it, and links this computer to the plan with a device token — the same `ghp_…` token the AI proxy
//! has always used.

use crate::pro::{parse_error, ProError, ProMe};
use crate::util::home;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

/// The two ways to sign in. Both are OAuth through the gateway, which keeps the client secrets.
pub const PROVIDERS: [&str; 2] = ["google", "github"];

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Providers {
    pub google: bool,
    pub github: bool,
}

/// The person signed in, as the gateway describes them.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct AccountUser {
    pub id: String,
    pub email: String,
    pub name: String,
    /// The GitHub login (@username), when the account was signed in with GitHub.
    pub username: String,
    pub picture: String,
    pub providers: Providers,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct AccountDevice {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub last_seen_at: String,
}

/// One plan on the account, as `GET /api/account` lists it: the same fields as `/v1/me`, plus its computers.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct AccountSubscription {
    pub subscription_id: String,
    #[serde(flatten)]
    pub plan: ProMe,
    pub usable: bool,
    pub devices: Vec<AccountDevice>,
}

/// The signed-in account and its plans. Also kept in account.json so the interface can show the last known state offline.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct AccountView {
    pub user: AccountUser,
    pub subscriptions: Vec<AccountSubscription>,
    /// Why this computer could not be linked to the account's plan, such as the plan using all its computers. Local only.
    #[serde(skip_deserializing)]
    pub device_error: String,
}

impl AccountView {
    /// The account's usable plan for this app's product, if it has one.
    pub fn own_plan(&self) -> Option<&AccountSubscription> {
        self.subscriptions.iter().find(|s| s.plan.product == crate::PRODUCT && s.usable)
    }
}

/// The account session kept between runs: the gateway's token and who it belongs to. The token itself lives in
/// Windows Credential Manager, like the service keys.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub token: String,
    pub user: AccountUser,
}

/// Where the browser sign-in starts: the app opens `url` and polls `/api/auth/token` with `code`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct AuthStart {
    pub code: String,
    pub url: String,
    pub interval: u64,
    pub expires_in: u64,
}

/// What one poll of the sign-in found, as the gateway answered it.
#[derive(Debug, Clone, PartialEq)]
pub enum AuthPoll {
    Pending,
    SignedIn(SignedIn),
    Failed { message: String },
}

/// A finished sign-in: the account session token and the account as it is at that moment.
#[derive(Debug, Clone, PartialEq)]
pub struct SignedIn {
    pub token: String,
    pub view: AccountView,
}

/// What the interface gets from one poll of the sign-in.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AccountPoll {
    Pending,
    SignedIn { view: AccountView },
    Failed { message: String },
}

// ---- parsing (pure, unit tested)

/// The sentence the interface shows when a sign-in did not finish.
fn signin_error(status: u16, body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    match v["error"].as_str().unwrap_or("") {
        "expired" => "This sign-in link has expired. Try again.".into(),
        "invalid" => "This sign-in link is no longer valid. Try again.".into(),
        "provider_error" => {
            let m = v["message"].as_str().unwrap_or("").trim();
            if m.is_empty() {
                "Sign-in could not be completed. Try again.".into()
            } else {
                m.into()
            }
        }
        _ => {
            let e = parse_error(status, body);
            if e.message.is_empty() {
                format!("Sign-in failed (HTTP {status}).")
            } else {
                e.message
            }
        }
    }
}

/// The body of a finished sign-in: the account token, who it belongs to and the plans on the account.
fn parse_signed_in(v: &Value) -> Option<SignedIn> {
    let token = v["account_token"].as_str().unwrap_or("").to_string();
    let view = serde_json::from_value::<AccountView>(json!({
        "user": v.get("user").cloned().unwrap_or(Value::Null),
        "subscriptions": v.get("subscriptions").cloned().unwrap_or(json!([])),
    }))
    .unwrap_or_default();
    (!token.is_empty() && !view.user.id.is_empty()).then_some(SignedIn { token, view })
}

/// Reads one answer of `/api/auth/token`: 202 waits, 200 signs in, anything else says why not.
pub fn parse_auth_poll(status: u16, body: &str) -> AuthPoll {
    if status == 202 {
        return AuthPoll::Pending;
    }
    if status == 200 {
        let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        if let Some(done) = parse_signed_in(&v) {
            return AuthPoll::SignedIn(done);
        }
        return AuthPoll::Failed { message: "The gateway did not finish the sign-in. Try again.".into() };
    }
    AuthPoll::Failed { message: signin_error(status, body) }
}

pub fn parse_account(status: u16, body: &str) -> Result<AccountView, ProError> {
    if status != 200 {
        return Err(parse_error(status, body));
    }
    serde_json::from_str::<AccountView>(body).map_err(|e| ProError { code: "invalid".into(), message: format!("The account could not be read: {e}"), ..Default::default() })
}

fn strange(e: impl std::fmt::Display) -> ProError {
    ProError { code: "invalid".into(), message: format!("The gateway answered something unexpected: {e}"), ..Default::default() }
}

// ---- the saved copy for offline display

pub fn saved_path() -> std::path::PathBuf {
    home().join("account.json")
}

pub fn load_saved() -> Option<AccountView> {
    let raw = std::fs::read(saved_path()).ok()?;
    serde_json::from_slice(&raw).ok()
}

pub fn save_saved(view: Option<&AccountView>) {
    let path = saved_path();
    let _ = std::fs::create_dir_all(home());
    match view {
        Some(v) => {
            let _ = crate::config::write_atomic(&path, &serde_json::to_vec(v).unwrap_or_default());
        }
        None => {
            let _ = std::fs::remove_file(&path);
        }
    }
}

// ---- HTTP

async fn call(http: &reqwest::Client, method: reqwest::Method, path: &str, bearer: Option<&str>, body: Option<&Value>) -> Result<(u16, String), ProError> {
    let url = format!("{}{}", crate::pro::base(), path);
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
    let res = req.send().await.map_err(|e| ProError {
        code: "network".into(),
        message: format!("Can't reach {} at {}. Check your internet connection. ({e})", crate::services::pro_name(), crate::pro::base()),
        ..Default::default()
    })?;
    let status = res.status().as_u16();
    let text = res.text().await.unwrap_or_default();
    Ok((status, text))
}

/// Starts a sign-in at the gateway: a one-time code and the address to open in the browser.
pub async fn auth_start(http: &reqwest::Client, provider: &str) -> Result<AuthStart, ProError> {
    let (status, text) = call(http, reqwest::Method::POST, "/api/auth/start", None, Some(&json!({ "provider": provider }))).await?;
    if status != 201 && status != 200 {
        return Err(parse_error(status, &text));
    }
    serde_json::from_str::<AuthStart>(&text).map_err(strange)
}

/// One poll of `/api/auth/token`. Never errors: a failed sign-in comes back as `Failed` with a sentence.
pub async fn auth_poll(http: &reqwest::Client, code: &str) -> AuthPoll {
    match call(http, reqwest::Method::POST, "/api/auth/token", None, Some(&json!({ "code": code }))).await {
        Ok((status, text)) => parse_auth_poll(status, &text),
        Err(e) => AuthPoll::Failed { message: e.friendly() },
    }
}

/// Signs in with the GitHub account the app already uses: the token of its own `gh` login. The gateway asks GitHub
/// who it belongs to and returns an ordinary account session — no browser and no second GitHub sign-in.
pub async fn github_signin(http: &reqwest::Client, access_token: &str) -> Result<SignedIn, ProError> {
    let (status, text) = call(http, reqwest::Method::POST, "/api/auth/github/token", None, Some(&json!({ "access_token": access_token }))).await?;
    if status != 200 {
        return Err(parse_error(status, &text));
    }
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    parse_signed_in(&v).ok_or_else(|| ProError { code: "invalid".into(), message: "The gateway did not finish the sign-in. Try again.".into(), ..Default::default() })
}

/// The account's picture as a `data:` address, so the page can show it without loading anything from the web.
pub async fn avatar(http: &reqwest::Client, url: &str) -> Option<String> {
    const BIGGEST: usize = 512 * 1024;
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return None;
    }
    let res = http.get(url).timeout(Duration::from_secs(10)).send().await.ok()?;
    if !res.status().is_success() {
        return None;
    }
    let mime = res.headers().get("content-type").and_then(|v| v.to_str().ok())?.split(';').next()?.trim().to_ascii_lowercase();
    if !matches!(mime.as_str(), "image/png" | "image/jpeg" | "image/jpg" | "image/webp" | "image/gif") {
        return None;
    }
    let bytes = res.bytes().await.ok()?;
    if bytes.is_empty() || bytes.len() > BIGGEST {
        return None;
    }
    use base64::Engine as _;
    let kind = if mime == "image/jpg" { "image/jpeg" } else { mime.as_str() };
    Some(format!("data:{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
}

/// The account and its plans as they are now.
pub async fn account(http: &reqwest::Client, token: &str) -> Result<AccountView, ProError> {
    let (status, text) = call(http, reqwest::Method::GET, "/api/account", Some(token), None).await?;
    parse_account(status, &text)
}

/// Links this computer to the account's plan: returns the device token the AI proxy expects.
pub async fn account_device(http: &reqwest::Client, token: &str, product: &str, device_name: &str) -> Result<String, ProError> {
    let (status, text) = call(http, reqwest::Method::POST, "/api/account/device", Some(token), Some(&json!({ "product": product, "device_name": device_name }))).await?;
    if status != 200 {
        return Err(parse_error(status, &text));
    }
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    v["device_token"].as_str().filter(|t| !t.is_empty()).map(String::from).ok_or_else(|| ProError { code: "invalid".into(), message: "The gateway sent no device key.".into(), ..Default::default() })
}

/// A checkout page for the signed-in account: the plan bought there is tied to it on payment.
pub async fn checkout(http: &reqwest::Client, token: &str, product: &str, tier: &str) -> Result<String, ProError> {
    let (status, text) = call(http, reqwest::Method::POST, "/api/account/checkout", Some(token), Some(&json!({ "product": product, "tier": tier }))).await?;
    if status != 200 {
        return Err(parse_error(status, &text));
    }
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    v["url"].as_str().filter(|u| !u.is_empty()).map(String::from).ok_or_else(|| ProError { code: "invalid".into(), message: "The gateway sent no checkout address.".into(), ..Default::default() })
}

/// Ends the account session on the gateway. A session that is already gone counts as ended.
pub async fn logout(http: &reqwest::Client, token: &str) -> Result<(), ProError> {
    let (status, text) = call(http, reqwest::Method::POST, "/api/account/logout", Some(token), None).await?;
    if status == 200 || status == 401 {
        return Ok(());
    }
    Err(parse_error(status, &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plan of the other product, which is not this app's.
    fn other_product() -> &'static str {
        if crate::PRODUCT == "ghost" {
            "patrol"
        } else {
            "ghost"
        }
    }

    /// One plan on the account, as the gateway lists it for `product`.
    fn sub_json(product: &str) -> String {
        format!(r#"{{"subscription_id":"mem_1","product":"{product}","tier_key":"pro","tier_name":"Pro","status":"active","commercial_licence":true,"allowance_usd":28.5,"used_period_usd":1.2,"used_week_usd":0.6,"used_5h_usd":0.1,"limits":{{"five_hour_usd":2.85,"week_usd":14.25,"month_usd":28.5,"max_parallel":2,"max_repos":null,"devices":2}},"period_start":"2026-12-30T00:00:00.000Z","period_end":"2099-01-29T00:00:00.000Z","cancel_at_period_end":false,"remaining_usd":27.3,"portal_url":"https://whop.test/manage/mem_1","upgrade_url":"http://pro.test/#x","usable":true,"devices":[{{"id":"dev_1","name":"DESKTOP-1","created_at":"2026-12-30T00:00:00.000Z","last_seen_at":"2026-12-30T00:00:00.000Z"}}]}}"#)
    }

    #[test]
    fn an_account_is_read_from_the_gateway_json() {
        let sub = sub_json(crate::PRODUCT);
        let body = format!(r#"{{"user":{{"id":"usr_1","email":"rixban@gmail.com","name":"Rixban","username":"Gh0st2222","picture":"https://pic.test/a.png","providers":{{"google":true,"github":true}}}},"subscriptions":[{sub}]}}"#);
        let view = parse_account(200, &body).unwrap();
        assert_eq!((view.user.email.as_str(), view.user.name.as_str(), view.user.username.as_str()), ("rixban@gmail.com", "Rixban", "Gh0st2222"));
        assert!(view.user.providers.google && view.user.providers.github);
        assert_eq!(view.subscriptions.len(), 1);
        let own = view.own_plan().unwrap();
        assert_eq!((own.subscription_id.as_str(), own.plan.tier_key.as_str(), own.plan.tier_name.as_str()), ("mem_1", "pro", "Pro"));
        assert_eq!((own.plan.allowance_usd, own.plan.remaining_usd, own.plan.limits.devices), (28.5, 27.3, 2));
        assert_eq!(own.devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["DESKTOP-1"]);
        assert!(own.usable);
        // The interface gets the plan fields at the top level, the way the gateway writes them.
        let shown = serde_json::to_value(&view).unwrap();
        assert_eq!(shown["subscriptions"][0]["tier_name"], "Pro");
        assert_eq!(shown["subscriptions"][0]["devices"][0]["name"], "DESKTOP-1");
        assert_eq!(shown["device_error"], "");
        // A failed call keeps the gateway's code, so a dead session can be told from a network problem.
        let dead = parse_account(401, r#"{"error":{"code":"bad_account_token","message":"Sign in again."}}"#).unwrap_err();
        assert_eq!(dead.code, "bad_account_token");
    }

    #[test]
    fn a_plan_of_another_product_or_a_paused_one_is_not_ours() {
        let other = sub_json(other_product());
        let pre = sub_json(crate::PRODUCT).replace(r#""usable":true"#, r#""usable":false"#);
        let view = parse_account(200, &format!(r#"{{"user":{{"id":"usr_1"}},"subscriptions":[{other},{pre}]}}"#)).unwrap();
        assert!(view.own_plan().is_none());
        assert_eq!(view.subscriptions.len(), 2);
        // The last known copy for offline display drops what was only known locally.
        let mut saved = view.clone();
        saved.device_error = "This plan already has its maximum number of computers linked.".into();
        let back: AccountView = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(back.device_error, "");
        assert_eq!(back.user.id, "usr_1");
        assert_eq!(back.subscriptions[0].subscription_id, "mem_1");
    }

    #[test]
    fn a_sign_in_poll_waits_signs_in_or_says_why_not() {
        assert_eq!(parse_auth_poll(202, r#"{"status":"pending"}"#), AuthPoll::Pending);
        let ok = parse_auth_poll(200, &format!(r#"{{"account_token":"ghs_abc","provider":"google","user":{{"id":"usr_1","email":"rixban@gmail.com","providers":{{"google":true}}}},"subscriptions":[{}]}}"#, sub_json(crate::PRODUCT)));
        match ok {
            AuthPoll::SignedIn(done) => {
                assert_eq!(done.token, "ghs_abc");
                assert_eq!(done.view.user.email, "rixban@gmail.com");
                assert!(done.view.own_plan().is_some());
            }
            other => panic!("expected a sign-in, got {other:?}"),
        }
        // No token: never treated as signed in.
        assert!(matches!(parse_auth_poll(200, r#"{"user":{"id":"usr_1"}}"#), AuthPoll::Failed { .. }));
        let cancelled = parse_auth_poll(400, r#"{"error":"provider_error","message":"Sign-in was cancelled in the browser."}"#);
        assert_eq!(cancelled, AuthPoll::Failed { message: "Sign-in was cancelled in the browser.".into() });
        assert_eq!(parse_auth_poll(400, r#"{"error":"expired"}"#), AuthPoll::Failed { message: "This sign-in link has expired. Try again.".into() });
        assert_eq!(parse_auth_poll(400, r#"{"error":"invalid"}"#), AuthPoll::Failed { message: "This sign-in link is no longer valid. Try again.".into() });
        assert!(matches!(parse_auth_poll(502, "Bad gateway"), AuthPoll::Failed { .. }));
        // The form the interface reads.
        let wire = serde_json::to_value(AccountPoll::SignedIn { view: parse_account(200, &format!(r#"{{"user":{{"id":"usr_1"}},"subscriptions":[{}]}}"#, sub_json(crate::PRODUCT))).unwrap() }).unwrap();
        assert_eq!(wire["state"], "signed_in");
        assert_eq!(wire["view"]["subscriptions"][0]["tier_key"], "pro");
        assert_eq!(serde_json::to_value(AccountPoll::Pending).unwrap()["state"], "pending");
    }

    #[test]
    fn github_token_sign_in_reads_the_same_session_as_a_browser_sign_in() {
        let body = format!(r#"{{"account_token":"ghs_gh","provider":"github","user":{{"id":"usr_1","email":"ada@example.com","name":"Ada L.","username":"ada","providers":{{"github":true}}}},"subscriptions":[{}]}}"#, sub_json(crate::PRODUCT));
        let done = parse_signed_in(&serde_json::from_str(&body).unwrap()).unwrap();
        assert_eq!(done.token, "ghs_gh");
        assert_eq!((done.view.user.name.as_str(), done.view.user.username.as_str(), done.view.user.email.as_str()), ("Ada L.", "ada", "ada@example.com"));
        assert!(done.view.own_plan().is_some());
        // An error body is never a sign-in, and an account without a username still reads (older answers, Google).
        assert!(parse_signed_in(&json!({"error":{"code":"bad_github_token"}})).is_none());
        let bare = parse_signed_in(&json!({"account_token":"ghs_x","user":{"id":"usr_2"},"subscriptions":[]})).unwrap();
        assert_eq!(bare.view.user.username, "");
    }

    #[test]
    fn sign_in_start_keeps_the_code_address_and_interval() {
        let start: AuthStart = serde_json::from_str(r#"{"code":"ghl_abc","url":"http://pro.test/auth/google/start?code=ghl_abc","interval":2,"expires_in":900}"#).unwrap();
        assert_eq!((start.code.as_str(), start.url.as_str(), start.interval, start.expires_in), ("ghl_abc", "http://pro.test/auth/google/start?code=ghl_abc", 2, 900));
        let e = ProError { code: "auth_unavailable".into(), ..Default::default() };
        assert!(e.friendly().contains("isn't set up"), "{}", e.friendly());
    }
}
