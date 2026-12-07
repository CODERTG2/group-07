use tokio_util::sync::CancellationToken;

use crate::config::SandboxMode;

pub mod workspace;

#[derive(Debug, Clone, PartialEq)]
pub struct ExecutorInfo {
    pub mode: SandboxMode,
    pub os: String,                 // std::env::consts::OS for local
    pub shell: String,              // path of the shell used for Program::shell
    pub workspace_display: String,  // the workspace path seen by commands
    pub path_alias: Option<String>, 
}

#[derive(Debug, Clone, PartialEq)]
pub enum Program {
    Shell(String),
    Argv(Vec<String>),
}

#[derive(Debug, Clone)]
pub struct ExecRequest {
    pub program: Program,
    pub stdin: Option<String>,
    pub timeout: std::time::Duration,
    pub env: Vec<(String, String)>,
    pub output_limit: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExecOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub canceled: bool,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ExecError {
    #[error("Failed to launch: {0}")]
    Launch(String),
    #[error("Sandbox unavailable: {0}")]
    SandboxUnavailable(String),
}

#[async_trait::async_trait]
pub trait Executor: Send + Sync {
    fn info(&self) -> ExecutorInfo;
    async fn run(
        &self,
        request: ExecRequest,
        cancel: CancellationToken,
    ) -> Result<ExecOutput, ExecError>;
}
