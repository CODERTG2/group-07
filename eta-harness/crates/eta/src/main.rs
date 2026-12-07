mod approval;
mod cli;
mod renderer;
mod repl;

use approval::TerminalPermissionSystem;
use clap::Parser;
use cli::Cli;
use colored::*;
use eta_core::agent::{Agent, AgentSpecs, LoopSettings};
use eta_core::approval::{ApprovalPolicy, ToolPermissions};
use eta_core::config::{ProviderConfig, SandboxMode};
use eta_core::event::AgentEvent;
use eta_core::exec::workspace::Workspace;
use eta_core::exec::{ExecError, ExecOutput, ExecRequest, Executor, ExecutorInfo};
use eta_core::tool::read_file::ReadFileTool;
use eta_core::tool::registry::ToolRegistry;
use renderer::TerminalRenderer;
use repl::{Repl, ReplAction};
use std::env;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

struct NoShell {
    workspace_display: String,
}

#[async_trait::async_trait]
impl Executor for NoShell {
    fn info(&self) -> ExecutorInfo {
        ExecutorInfo {
            mode: SandboxMode::Local,
            os: std::env::consts::OS.into(),
            shell: "none".into(),
            workspace_display: self.workspace_display.clone(),
            path_alias: None,
        }
    }

    async fn run(&self, _: ExecRequest, _: CancellationToken) -> Result<ExecOutput, ExecError> {
        Err(ExecError::Launch("no shell yet".into()))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Cli::parse();

    let cwd = args
        .cwd
        .clone()
        .unwrap_or_else(|| env::current_dir().unwrap_or_default());

    let perm_mode = args.permissions.into();

    println!(
        "{} {}",
        "eta".cyan().bold(),
        format!("v{}", env!("CARGO_PKG_VERSION")).dimmed()
    );

    print_status_bar(&args, perm_mode, &cwd);
    println!();

    let perm_system = Arc::new(TerminalPermissionSystem::new());
    let mut renderer = TerminalRenderer::new(args.verbose);

    let provider = eta_providers::build_provider(&ProviderConfig {
        kind: "openai-compatible".into(),
        base_url: Some(args.base_url.clone()),
        model: args.model.clone(),
        api_key_env: None,
        max_tokens: None,
        context_window: None,
        extra: Default::default(),
    })?;

    let executor = Arc::new(NoShell {
        workspace_display: cwd.display().to_string(),
    });

    let mut tools = ToolRegistry::new();
    tools.register(Arc::new(ReadFileTool::new()))?;
    let os = std::env::consts::OS;
    let workspace = Arc::new(Workspace::new(&cwd, None)?);
    let cwd_str = workspace.root().display();

    let specs = AgentSpecs {
        provider,
        tools,
        policy: ApprovalPolicy { mode: perm_mode },
        system_prompt: format!(
            "You are a helpful coding assistant running on `{}` and \
                                your working directory is `{}`; use paths relative to it",
            os, cwd_str
        ),
        workspace,
        executor,
        settings: LoopSettings {
            model: args.model.clone(),
            max_steps: 30,
            max_tokens: None,
            max_tool_output_bytes: 30000,
            context_window: None,
            extra: Default::default(),
        },
    };

    let mut agent = Agent::new(specs);

    if let Some(ref prompt) = args.prompt {
        execute_turn(&mut agent, prompt, perm_system.as_ref(), &mut renderer).await?;
        return Ok(());
    }

    loop {
        match Repl::prompt()? {
            ReplAction::Prompt(user_prompt) => {
                if let Err(e) = execute_turn(
                    &mut agent,
                    &user_prompt,
                    perm_system.as_ref(),
                    &mut renderer,
                )
                .await
                {
                    eprintln!("{} Execution error: {}", "✗".red(), e);
                }
            }
            ReplAction::Clear => { // TODO: decouple clear_screen() from agent.clear() 
                agent.clear();
                Repl::clear_screen();
                continue;
            }
            ReplAction::Status => {
                println!();
                println!(
                    "{}",
                    "── Session Status ────────────────────────────────────"
                        .cyan()
                        .bold()
                );
                print_status_bar(&args, perm_mode, &cwd);
                println!(
                    "{}",
                    "──────────────────────────────────────────────────────"
                        .cyan()
                        .bold()
                );
                println!();
                continue;
            }
            ReplAction::Handled => {
                continue;
            }
            ReplAction::Exit => {
                break;
            }
        }
    }

    Ok(())
}

async fn execute_turn(
    agent: &mut Agent,
    prompt: &str,
    approver: &TerminalPermissionSystem,
    renderer: &mut TerminalRenderer,
) -> Result<(), Box<dyn std::error::Error>> {
    let (event_tx, mut event_rx) = mpsc::unbounded_channel::<AgentEvent>();

    let render = async {
        while let Some(event) = event_rx.recv().await {
            renderer.handle_event(&event);

            if matches!(event, AgentEvent::TurnEnd { .. }) {
                break;
            }
        }
    };

    tokio::join!(
        agent.run_turn(
            prompt.to_string(),
            &event_tx,
            approver,
            CancellationToken::new()
        ),
        render
    );
    Ok(())
}

fn print_status_bar(args: &Cli, perm_mode: ToolPermissions, cwd: &std::path::Path) {
    println!("  {}   {}", "Model:".bold(), args.model.green());
    println!("  {}   {:?}", "Policy:".bold(), perm_mode);
    println!(
        "  {}     {}",
        "Cwd:".bold(),
        cwd.display().to_string().dimmed()
    );
}
