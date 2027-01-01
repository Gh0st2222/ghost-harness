use crate::services::{self, Api, Service};
use crate::util::home;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    /// Where models came from before several services could be connected. Only read to bring old settings and sessions along.
    pub provider: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub custom_url: String,
    /// The services in use, by id.
    pub connected: Vec<String>,
    /// Services the user added, and known ones at another address.
    pub own: Vec<Service>,
    /// The model for new sessions, as "service:model".
    pub model: String,
    pub effort: String,
    pub mode: Mode,
    pub theme: String,
    /// Which looks these settings know. Blood came with the first.
    pub looks: u32,
    /// Which window opens: "blood", or "web" for the earlier one. Empty until somebody chooses, which means Blood.
    pub window: String,
    pub text_size: u8,
    pub notify: bool,
    /// Tell the user when the agent's score stands still, or its commits lead nowhere, although it was told so.
    pub score_notice: bool,
    /// The folder for a second copy of projects, chats and notes. Empty for none.
    pub copy_to: String,
    /// Tells this installation's copy from that of another one.
    pub copy_id: String,
    /// Projects whose commits go to their remote by themselves.
    pub auto_push: Vec<String>,
    /// Ask GitHub for a new version of Ghost now and then.
    pub updates: bool,
    pub web_search: bool,
    /// Ask the provider's own search, which costs money, when the free sources can't help.
    pub paid_search: bool,
    pub final_check: bool,
    /// The computer doesn't go to sleep while the agent works.
    pub keep_awake: bool,
    /// Look for new errors after each edit and tell the model.
    pub code_check: bool,
    pub real_input: bool,
    /// Programs the agent starts open on a desktop of their own that nobody sees.
    pub hidden_screen: bool,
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
    /// Old notes of the Rust compiler are cleared in projects the agent works in.
    pub tidy: bool,
    /// The agent's browser is a copy of the one the user uses most.
    pub your_browser: bool,
    /// Changes are reviewed before they are pushed.
    pub push_review: bool,
    pub recent_projects: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            provider: "go".into(),
            custom_url: String::new(),
            connected: vec![],
            own: vec![],
            model: "go:deepseek-v4.1-flash".into(),
            effort: "high".into(),
            mode: Mode::Auto,
            theme: "blood".into(),
            looks: 0,
            window: String::new(),
            text_size: 14,
            notify: true,
            score_notice: true,
            copy_to: String::new(),
            copy_id: String::new(),
            auto_push: vec![],
            updates: true,
            web_search: true,
            paid_search: false,
            final_check: true,
            keep_awake: true,
            code_check: true,
            real_input: false,
            hidden_screen: true,
            compact_at: 300_000,
            shell_timeout: 120,
            allowed_apps: vec![],
            allowed_commands: BTreeMap::new(),
            mcp: BTreeMap::new(),
            allowed_tools: BTreeMap::new(),
            undo_days: 30,
            tidy: true,
            your_browser: true,
            push_review: true,
            recent_projects: vec![],
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = home().join("settings.json");
        let mut s = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| {
                // Keep the unreadable file so nothing the user wrote is lost.
                let _ = std::fs::copy(&path, home().join("settings.broken.json"));
                Self::default()
            }),
            Err(_) => Self::default(),
        };
        s.bring_along();
        s
    }

    /// Settings from before several services could be connected.
    fn bring_along(&mut self) {
        // Graphite was what everybody had without choosing it. Whoever picks it from now on keeps it.
        if std::mem::replace(&mut self.looks, 1) == 0 && self.theme == "graphite" {
            self.theme = "blood".into();
        }
        if !self.custom_url.is_empty() {
            let url = std::mem::take(&mut self.custom_url);
            if self.own.iter().all(|o| o.id != "custom") {
                self.own.push(Service { id: "custom".into(), name: "My server".into(), url, api: Api::Chat, keyless: true, ..Default::default() });
            }
        }
        self.model = self.full(&self.model);
        if self.connected.is_empty() && self.service(&self.provider).is_some_and(|p| self.key(&p).is_some() || p.id == "custom") {
            self.connected.push(self.provider.clone());
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        std::fs::create_dir_all(home())?;
        write_atomic(&home().join("settings.json"), serde_json::to_string_pretty(self)?.as_bytes())
    }

    /// A service by its id. What the user entered goes first, so a known one can be at another address.
    pub fn service(&self, id: &str) -> Option<Service> {
        self.own.iter().find(|s| s.id == id).cloned().or_else(|| services::find(id))
    }

    /// Models are written as "service:model". Older sessions have only the model.
    pub fn full(&self, model: &str) -> String {
        match model.split_once(':') {
            Some((s, _)) if self.service(s).is_some() => model.into(),
            _ => format!("{}:{model}", self.provider),
        }
    }

    /// A model that isn't in any list.
    pub fn unknown(&self, id: &str) -> crate::models::Model {
        let id = self.full(id);
        crate::models::Model::unknown(&id, id.split_once(':').and_then(|(s, _)| self.service(s)).as_ref())
    }

    /// Whether a service can be used now.
    pub fn usable(&self, id: &str) -> bool {
        self.connected.iter().any(|c| c == id) && self.service(id).is_some_and(|s| s.keyless || self.key(&s).is_some())
    }

    pub fn ready(&self) -> bool {
        self.connected.iter().any(|c| self.usable(c))
    }

    /// Keys live in Windows Credential Manager, never in the settings file.
    pub fn key(&self, service: &Service) -> Option<String> {
        // An empty one stands for having none at all, whatever is stored.
        if let Ok(key) = std::env::var("GHOST_API_KEY") {
            return Some(key).filter(|k| !k.is_empty());
        }
        keyring::Entry::new(SERVICE, service.account()).ok()?.get_password().ok()
    }

    pub fn set_key(&self, service: &Service, key: &str) -> anyhow::Result<()> {
        if std::env::var_os("GHOST_API_KEY").is_some() {
            return Ok(());
        }
        let entry = keyring::Entry::new(SERVICE, service.account())?;
        if key.trim().is_empty() {
            let _ = entry.delete_credential();
        } else {
            entry.set_password(key.trim())?;
        }
        Ok(())
    }
}

/// The account session token (Continue with Google / GitHub). Lives in Windows Credential Manager like the service keys.
/// In tests nothing is stored there: the key comes from the environment and an account lasts as long as the app runs.
pub fn account_token() -> Option<String> {
    if std::env::var_os("GHOST_API_KEY").is_some() {
        return None;
    }
    keyring::Entry::new(SERVICE, "account").ok()?.get_password().ok().filter(|t| !t.is_empty())
}

pub fn set_account_token(token: &str) -> anyhow::Result<()> {
    if std::env::var_os("GHOST_API_KEY").is_some() {
        return Ok(());
    }
    let entry = keyring::Entry::new(SERVICE, "account")?;
    if token.trim().is_empty() {
        let _ = entry.delete_credential();
    } else {
        entry.set_password(token.trim())?;
    }
    Ok(())
}

pub fn write_atomic(path: &std::path::Path, data: &[u8]) -> anyhow::Result<()> {
    replace(path, data, true)
}

/// `flush` waits until the new file is really on the disk. Without that, a power cut can leave an empty file in its place.
pub(crate) fn replace(path: &std::path::Path, data: &[u8], flush: bool) -> anyhow::Result<()> {
    use std::io::Write;
    // A name of its own, because a second Ghost may save the same file at this moment.
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let tmp = path.with_extension(format!("{}-{}.tmp", std::process::id(), COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let write = || {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        if flush {
            f.sync_data()?;
        }
        drop(f);
        std::fs::rename(&tmp, path)
    };
    write().inspect_err(|_| drop(std::fs::remove_file(&tmp)))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_keep_working() {
        let mut s: Settings = serde_json::from_str(r#"{"provider":"custom","custom_url":"http://localhost:1234/v1","model":"qwen3:8b"}"#).unwrap();
        s.bring_along();
        assert_eq!((s.model.as_str(), s.connected.as_slice()), ("custom:qwen3:8b", &["custom".to_string()][..]));
        assert_eq!(s.service("custom").unwrap().url, "http://localhost:1234/v1");
        assert_eq!(s.full("custom:qwen3:8b"), "custom:qwen3:8b");
        assert_eq!(s.full("anthropic:claude-opus-5-6"), "anthropic:claude-opus-5-6");
        let again: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(again.own, s.own);
    }

    #[test]
    fn the_old_default_look_gives_way_once() {
        let read = |t: &str| {
            let mut s: Settings = serde_json::from_str(t).unwrap();
            s.bring_along();
            (s.theme, s.looks)
        };
        assert_eq!(read("{}"), ("blood".into(), 1));
        assert_eq!(read(r#"{"theme":"graphite"}"#), ("blood".into(), 1));
        assert_eq!(read(r#"{"theme":"graphite","looks":1}"#), ("graphite".into(), 1));
        assert_eq!(read(r#"{"theme":"paper"}"#), ("paper".into(), 1));
    }

    #[test]
    fn many_save_the_same_file() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("settings.json");
        std::thread::scope(|s| {
            for i in 0..8 {
                let file = &file;
                s.spawn(move || (0..20).for_each(|_| write_atomic(file, format!("{i}").repeat(500).as_bytes()).unwrap()));
            }
        });
        let now = std::fs::read_to_string(&file).unwrap();
        assert!(now.len() == 500 && now.chars().all(|c| now.starts_with(c)));
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
    }
}
