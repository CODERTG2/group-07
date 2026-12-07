use crate::chat_completion::ChatCompletionProvider;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
mod chat_completion;
mod convert;

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("unknown provider kind: {0}")]
    UnknownKind(String),
    #[error("provider kind `{kind}` needs `api_key_env`")]
    MissingApiKeyEnv { kind: String },
    #[error("environmental variable `{0}` (api_key_env) is not set ")]
    MissingApiKey(String),
    #[error("{0}")]
    Other(String),
}

pub fn build_provider(
    cfg: &eta_core::config::ProviderConfig,
) -> Result<std::sync::Arc<dyn eta_core::provider::Provider>, BuildError> {
    build_provider_with(cfg, &|i| std::env::var(i).ok())
}

pub fn build_provider_with(
    cfg: &eta_core::config::ProviderConfig,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<std::sync::Arc<dyn eta_core::provider::Provider>, BuildError> {
    let (default_url, key_required) = match cfg.kind.as_str() {
        "openai-compatible" => (None, false),
        "ollama" => (Some("http://localhost:11434/v1"), false),
        "openai" => (Some("https://api.openai.com/v1"), true),
        "openrouter" => (Some("https://openrouter.ai/api/v1"), true),
        _ => return Err(BuildError::UnknownKind(cfg.kind.clone())),
    };

    let api_key = match &cfg.api_key_env {
        Some(v) => Some(env(v).ok_or_else(|| BuildError::MissingApiKey(v.clone()))?),
        None if key_required => {
            return Err(BuildError::MissingApiKeyEnv {
                kind: cfg.kind.clone(),
            });
        }
        None => None,
    };

    let base_url = cfg
        .base_url
        .clone()
        .or(default_url.map(String::from))
        .ok_or_else(|| BuildError::Other("openai-compatible needs base_url".into()))?;

    Ok(Arc::new(ChatCompletionProvider {
        client: reqwest::Client::new(),
        base_url,
        api_key,
        next_id: Arc::new(AtomicU64::new(0)),
    }))
}
