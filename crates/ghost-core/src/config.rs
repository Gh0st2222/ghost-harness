use crate::util::home;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const GO_URL: &str = "https://opencode.ai/inference/go/openai/v1";
pub const ZEN_URL: &str = "https://opencode.ai/inference/openai/v1";
pub const DEEPSEEK_URL: &str = "https://api.deepseek.com";
const SERVICE: &str = "Ghost Harness";

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Plan,
    Ask,
    #[default]
    Auto,
    Full,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct McpServer {
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub disabled: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// "go", "zen", "deepseek" or "custom"
    pub provider: String,
    pub custom_url: String,
    pub model: String,
    pub effort: String,
    pub mode: Mode,
    pub theme: String,
    pub text_size: u8,
    pub notify: bool,
    pub web_search: bool,
    /// Ask the provider's own search, which costs money, when the free sources can't help.
    pub paid_search: bool,
    pub final_check: bool,
    /// The computer doesn't go to sleep while the agent works.
    pub keep_awake: bool,
    /// Look for new errors after each edit and tell the model.
    pub code_check: bool,
    pub real_input: bool,
    pub compact_at: u64,
    pub shell_timeout: u64,
    /// Apps the agent may use without asking, by executable name.
    pub allowed_apps: Vec<String>,
    /// Command prefixes that never ask, by project path. "*" applies everywhere.
    pub allowed_commands: BTreeMap<String, Vec<String>>,
    pub mcp: BTreeMap<String, McpServer>,
    /// MCP tools that never ask, by server name.
    pub allowed_tools: BTreeMap<String, Vec<String>>,
    /// How many days after its last use a session can still be undone.
    pub undo_days: u32,
    pub recent_projects: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: "go".into(),
            custom_url: String::new(),
            model: "deepseek-v4.1-flash".into(),
            effort: "high".into(),
            mode: Mode::Auto,
            theme: "graphite".into(),
            text_size: 14,
            notify: true,
            web_search: true,
            paid_search: false,
            final_check: true,
            keep_awake: true,
            code_check: true,
            real_input: false,
            compact_at: 300_000,
            shell_timeout: 120,
            allowed_apps: vec![],
            allowed_commands: BTreeMap::new(),
            mcp: BTreeMap::new(),
            allowed_tools: BTreeMap::new(),
            undo_days: 30,
            recent_projects: vec![],
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = home().join("settings.json");
        let Ok(text) = std::fs::read_to_string(&path) else { return Self::default() };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            // Keep the unreadable file so nothing the user wrote is lost.
            let _ = std::fs::copy(&path, home().join("settings.broken.json"));
            Self::default()
        })
    }

    pub fn save(&self) -> anyhow::Result<()> {
        std::fs::create_dir_all(home())?;
        write_atomic(&home().join("settings.json"), serde_json::to_string_pretty(self)?.as_bytes())
    }

    pub fn base_url(&self) -> String {
        if let Ok(url) = std::env::var("GHOST_BASE_URL") {
            return url;
        }
        match self.provider.as_str() {
            "zen" => ZEN_URL.into(),
            "deepseek" => DEEPSEEK_URL.into(),
            "custom" => self.custom_url.trim_end_matches('/').into(),
            _ => GO_URL.into(),
        }
    }

    /// Go and pay-as-you-go use the same Console key.
    fn account(&self) -> &str {
        match self.provider.as_str() {
            "go" | "zen" => "opencode",
            other => other,
        }
    }

    /// Keys live in Windows Credential Manager, never in the settings file.
    pub fn key(&self) -> Option<String> {
        if let Ok(key) = std::env::var("GHOST_API_KEY") {
            return Some(key);
        }
        keyring::Entry::new(SERVICE, self.account()).ok()?.get_password().ok()
    }

    pub fn set_key(&self, key: &str) -> anyhow::Result<()> {
        let entry = keyring::Entry::new(SERVICE, self.account())?;
        if key.trim().is_empty() {
            let _ = entry.delete_credential();
        } else {
            entry.set_password(key.trim())?;
        }
        Ok(())
    }
}

pub fn write_atomic(path: &std::path::Path, data: &[u8]) -> anyhow::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}
