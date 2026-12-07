use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SandboxMode {
    #[default]
    Local,
    Docker,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderConfig {
    pub kind: String,
    pub base_url: Option<String>,
    pub model: String,
    pub api_key_env: Option<String>, // name of the env var, not the key itself
    pub max_tokens: Option<u32>,
    pub context_window: Option<u64>,

    #[serde(default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}
