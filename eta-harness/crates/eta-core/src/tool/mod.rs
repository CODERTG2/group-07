pub mod read_file;
pub mod registry;
use crate::approval::ToolApproval;
use crate::exec::Executor;
use crate::exec::workspace::Workspace;
use serde::Serialize;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ToolKind {
    Read,
    Edit,
    Execute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ToolOrigin {
    BuiltIn,
    GlobalConfig,
    UntrustedProject,
}

#[derive(Clone)]
pub struct ToolContext {
    pub workspace: Arc<Workspace>,
    pub executor: Arc<dyn Executor>,
    pub cancel: CancellationToken,
    pub call_id: String,
    pub max_output_bytes: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    pub output: String,
    pub is_error: bool,
    pub display: Option<String>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ToolError {
    #[error("{0}")]
    Invalid(String),
    #[error("cancelled")]
    Cancelled { output: String },
    #[error("{0}")]
    Fatal(String),
}

#[async_trait::async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &str;
    fn desc(&self) -> &str;
    fn parameters(&self) -> &serde_json::Value;
    fn kind(&self) -> ToolKind;

    fn origin(&self) -> ToolOrigin {
        ToolOrigin::BuiltIn
    }

    // returns a bool stating whether the tool takes user permission
    fn approval_override(&self) -> Option<ToolApproval> {
        None
    }

    fn describe_call(&self, _args: &serde_json::Value) -> Option<String> {
        None
    }

    async fn call(
        &self,
        args: serde_json::Value,
        context: &ToolContext,
    ) -> Result<ToolOutput, ToolError>;

    async fn preview(
        &self,
        _args: &serde_json::Value,
        _ctx: &ToolContext,
    ) -> Result<Option<String>, ToolError> {
        Ok(None)
    }
}
