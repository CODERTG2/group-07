use crate::message::{FinishReason, Message, ToolCall, Usage};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolSpec {
    pub name: String,
    pub desc: String,
    pub parameters: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompletionRequest {
    pub model: String,
    pub system: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    pub max_tokens: Option<u32>,
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    Text(String),
    Reasoning(String),
    ToolCall(ToolCall),
    Finish {
        usage: Option<Usage>,
        finish_reason: FinishReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("authentication failed: {0}")]
    Auth(String),
    #[error("rate limited")]
    RateLimited {
        retry_after: Option<std::time::Duration>,
    },
    #[error("server error: {0}")]
    Server(String),
    #[error("network error: {0}")]
    Network(String),
    #[error("context window exceeded: {0}")]
    ContextOverflow(String),
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    #[error("bad response: {0}")]
    BadResponse(String),
}

impl ProviderError {
    pub fn kind(&self) -> &'static str {
        match self {
            ProviderError::Auth(_) => "auth",
            ProviderError::RateLimited { .. } => "rate_limited",
            ProviderError::Server(_) => "server",
            ProviderError::Network(_) => "network",
            ProviderError::ContextOverflow(_) => "context_overflow",
            ProviderError::InvalidRequest(_) => "invalid_request",
            ProviderError::BadResponse(_) => "bad_response",
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(self.kind(), "rate_limited" | "server" | "network")
    }
}

pub type EventStream = futures::stream::BoxStream<'static, Result<StreamEvent, ProviderError>>;

#[async_trait::async_trait]
pub trait Provider: Send + Sync {
    fn name(&self) -> &str;
    async fn stream(&self, req: CompletionRequest) -> Result<EventStream, ProviderError>;
}

// TESTS
#[cfg(test)]
mod tests {
    use super::ProviderError::*;
    use std::time::Duration;

    #[test]
    fn retryable_errors_match_spec() {
        assert!(
            RateLimited {
                retry_after: Some(Duration::from_secs(1))
            }
            .retryable()
        );
        assert!(Server("x".into()).retryable());
        assert!(Network("x".into()).retryable());
        for e in [
            Auth("x".into()),
            ContextOverflow("x".into()),
            InvalidRequest("x".into()),
            BadResponse("x".into()),
        ] {
            assert!(!e.retryable(), "{e:?}");
        }
        assert_eq!(ContextOverflow("x".into()).kind(), "context_overflow");
        assert_eq!(RateLimited { retry_after: None }.kind(), "rate_limited");
    }
}
