//! The places models come from: which address each has, which format it speaks, and how to get a key.

use serde::{Deserialize, Serialize};

/// The format of requests and answers.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Api {
    /// `/chat/completions`, which most servers speak.
    #[default]
    Chat,
    /// `/messages`, made by Anthropic.
    Messages,
    /// `/responses`, which OpenAI's newer models need to think and use tools at the same time.
    Responses,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Service {
    pub id: String,
    pub name: String,
    pub about: String,
    pub url: String,
    pub api: Api,
    /// The page where the user gets a key.
    pub keys: String,
    /// Works without a key, like a server on this computer.
    pub keyless: bool,
}

type Row = (&'static str, &'static str, &'static str, &'static str, Api, &'static str);
/// Id, name, what it is, address, format and key page. Except for the first two, the ids are those of models.dev, where sizes and prices come from.
const KNOWN: &[Row] = &[
    ("go", "OpenCode Go", "The monthly plan", "https://opencode.ai/inference/go/openai/v1", Api::Chat, "https://opencode.ai/console"),
    ("zen", "OpenCode pay as you go", "Charged to your balance", "https://opencode.ai/inference/openai/v1", Api::Chat, "https://opencode.ai/console"),
    ("anthropic", "Anthropic", "Claude", "https://api.anthropic.com/v1", Api::Messages, "https://platform.claude.com/settings/keys"),
    ("openai", "OpenAI", "GPT", "https://api.openai.com/v1", Api::Responses, "https://platform.openai.com/api-keys"),
    ("google", "Google", "Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", Api::Chat, "https://aistudio.google.com/apikey"),
    ("openrouter", "OpenRouter", "Hundreds of models with one key", "https://openrouter.ai/api/v1", Api::Chat, "https://openrouter.ai/settings/keys"),
    ("deepseek", "DeepSeek", "A key from DeepSeek itself", "https://api.deepseek.com", Api::Chat, "https://platform.deepseek.com/api_keys"),
    ("xai", "xAI", "Grok", "https://api.x.ai/v1", Api::Chat, "https://console.x.ai"),
    ("mistral", "Mistral", "Mistral and Codestral", "https://api.mistral.ai/v1", Api::Chat, "https://console.mistral.ai/api-keys"),
    ("zai", "Z.ai", "GLM", "https://api.z.ai/api/paas/v4", Api::Chat, "https://z.ai/manage-apikey/apikey-list"),
    ("zai-coding-plan", "Z.ai coding plan", "GLM, as a monthly plan", "https://api.z.ai/api/coding/paas/v4", Api::Chat, "https://z.ai/manage-apikey/apikey-list"),
    ("moonshotai", "Moonshot AI", "Kimi", "https://api.moonshot.ai/v1", Api::Chat, "https://platform.moonshot.ai/console/api-keys"),
    ("minimax", "MiniMax", "MiniMax", "https://api.minimax.io/anthropic/v1", Api::Messages, "https://platform.minimax.io"),
    ("alibaba", "Alibaba Cloud", "Qwen", "https://dashscope-intl.aliyuncs.com/compatible-mode/v1", Api::Chat, "https://bailian.console.alibabacloud.com"),
    ("groq", "Groq", "Open models, very fast", "https://api.groq.com/openai/v1", Api::Chat, "https://console.groq.com/keys"),
    ("cerebras", "Cerebras", "Open models, very fast", "https://api.cerebras.ai/v1", Api::Chat, "https://cloud.cerebras.ai"),
    ("togetherai", "Together AI", "Open models", "https://api.together.xyz/v1", Api::Chat, "https://api.together.ai/settings/api-keys"),
    ("fireworks-ai", "Fireworks AI", "Open models", "https://api.fireworks.ai/inference/v1", Api::Chat, "https://app.fireworks.ai/settings/users/api-keys"),
    ("deepinfra", "DeepInfra", "Open models", "https://api.deepinfra.com/v1/openai", Api::Chat, "https://deepinfra.com/dash/api_keys"),
    ("huggingface", "Hugging Face", "Open models from many hosts", "https://router.huggingface.co/v1", Api::Chat, "https://huggingface.co/settings/tokens"),
    ("nvidia", "NVIDIA", "Open models, some for free", "https://integrate.api.nvidia.com/v1", Api::Chat, "https://build.nvidia.com/settings/api-keys"),
    ("vercel", "Vercel AI Gateway", "Hundreds of models with one key", "https://ai-gateway.vercel.sh/v1", Api::Chat, "https://vercel.com/ai-gateway"),
    ("ollama-cloud", "Ollama Cloud", "Open models on Ollama’s computers", "https://ollama.com/v1", Api::Chat, "https://ollama.com/settings/keys"),
    ("ollama", "Ollama", "Models on this computer", "http://127.0.0.1:11434/v1", Api::Chat, ""),
    ("lmstudio", "LM Studio", "Models on this computer", "http://127.0.0.1:1234/v1", Api::Chat, ""),
];

/// The Pro subscription service of this app. It is not in `KNOWN`: every known row comes from a public service list,
/// while Pro is this product's own gateway.
pub fn pro_row() -> Service {
    let (id, name) = if crate::PRODUCT == "patrol" { ("patrolpro", "PullPatrol Pro") } else { ("ghostpro", "Ghost Pro") };
    Service { id: id.into(), name: name.into(), about: "Included AI, one bill".into(), url: format!("{}/v1", crate::pro::PRO_URL), api: Api::Chat, keys: format!("{}/", crate::pro::PRO_URL), keyless: false }
}

/// The product's name for sentences, such as "Ghost Pro".
pub fn pro_name() -> &'static str {
    if crate::PRODUCT == "patrol" { "PullPatrol Pro" } else { "Ghost Pro" }
}

/// The Pro service's id in this app ("ghostpro" or "patrolpro").
pub fn pro_id() -> &'static str {
    if crate::PRODUCT == "patrol" { "patrolpro" } else { "ghostpro" }
}

pub fn known() -> impl Iterator<Item = Service> {
    KNOWN.iter().map(|(id, name, about, url, api, keys)| Service { id: (*id).into(), name: (*name).into(), about: (*about).into(), url: (*url).into(), api: *api, keys: (*keys).into(), keyless: keys.is_empty() }).chain(std::iter::once(pro_row()))
}

pub fn find(id: &str) -> Option<Service> {
    known().find(|s| s.id == id)
}

impl Service {
    pub fn opencode(&self) -> bool {
        matches!(self.id.as_str(), "go" | "zen")
    }

    /// The app's own Pro subscription service, reached through its gateway.
    pub fn pro(&self) -> bool {
        matches!(self.id.as_str(), "ghostpro" | "patrolpro")
    }

    /// Go and pay as you go use the same key.
    pub fn account(&self) -> &str {
        if self.opencode() { "opencode" } else { &self.id }
    }

    pub fn base(&self) -> String {
        if self.pro() {
            // The Pro gateway's address: the built-in one, or GHOST_PRO_URL for tests and local gateways.
            if let Ok(pro) = std::env::var("GHOST_PRO_URL") {
                let t = pro.trim().trim_end_matches('/');
                if !t.is_empty() {
                    return format!("{t}/v1");
                }
            }
            return format!("{}/v1", crate::pro::PRO_URL);
        }
        let url = self.url.trim().trim_end_matches('/');
        // For tests: everything goes to one server, and each service but the first has its own path there.
        match std::env::var("GHOST_BASE_URL") {
            Ok(test) if self.id == "go" => test,
            Ok(test) => format!("{test}/at/{}", self.id),
            Err(_) => url.into(),
        }
    }
}

/// Keys and prompts only travel encrypted, except to a server on this computer or in the own network.
pub fn check_url(url: &str) -> anyhow::Result<()> {
    let u = reqwest::Url::parse(url.trim()).map_err(|_| anyhow::anyhow!("This isn't an address. It looks like https://example.com/v1."))?;
    let host = u.host_str().unwrap_or("").trim_matches(['[', ']']).to_lowercase();
    let near = host == "localhost" || !host.contains('.') && !host.contains(':') || host.ends_with(".local") || host.ends_with(".lan") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| match ip {
        std::net::IpAddr::V4(v) => v.is_loopback() || v.is_private() || v.is_link_local() || v.octets()[0] == 100 && (64..128).contains(&v.octets()[1]),
        std::net::IpAddr::V6(v) => v.is_loopback() || v.segments()[0] & 0xfe00 == 0xfc00,
    });
    anyhow::ensure!(!host.is_empty() && (u.scheme() == "https" || u.scheme() == "http" && near), "The address has to begin with https://. Only a server in your own network may use http://.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_only_travel_encrypted() {
        for ok in ["https://api.example.com/v1", "http://localhost:1234/v1", "http://127.0.0.1:11434/v1", "http://192.168.1.20:8000/v1", "http://[::1]:80/v1", "http://nas:8080/v1", "http://100.80.1.2/v1"] {
            assert!(check_url(ok).is_ok(), "{ok}");
        }
        for bad in ["http://api.example.com/v1", "http://8.8.8.8/v1", "ftp://localhost/x", "example", "", "http://127.0.0.1.example.com/v1"] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
        assert!(known().all(|s| check_url(&s.url).is_ok()));
    }
}
