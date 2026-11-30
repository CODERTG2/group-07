mod approval;
mod cli;
mod mock;
mod renderer;
mod repl;

use approval::TerminalPermissionSystem;
use clap::Parser;
use cli::Cli;
use colored::*;
use eta_core::approval::Permissions;
use eta_core::event::AgentEvent;
use renderer::TerminalRenderer;
use repl::{Repl, ReplAction};
use std::env;
use std::sync::Arc;
use tokio::sync::mpsc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Cli::parse();

    let cwd = args
        .cwd
        .clone()
        .unwrap_or_else(|| env::current_dir().unwrap_or_default());

    let perm_mode: Permissions = args.permissions.into();

    println!(
        "{} {}",
        "eta".cyan().bold(),
        format!("v{}", env!("CARGO_PKG_VERSION")).dimmed()
    );
    print_status_bar(&args, perm_mode, &cwd);
    println!();

    let perm_system = Arc::new(TerminalPermissionSystem::new());
    let mut renderer = TerminalRenderer::new(args.verbose);

    if let Some(ref prompt) = args.prompt {
        execute_turn(prompt, &args, perm_system.clone(), &mut renderer).await?;
        return Ok(());
    }

    loop {
        match Repl::prompt()? {
            ReplAction::Prompt(user_prompt) => {
                if let Err(e) = execute_turn(&user_prompt, &args, perm_system.clone(), &mut renderer).await {
                    eprintln!("{} Execution error: {}", "✗".red(), e);
                }
            }
            ReplAction::Clear => {
                Repl::clear_screen();
                continue;
            }
            ReplAction::Status => {
                println!();
                println!("{}", "── Session Status ────────────────────────────────────".cyan().bold());
                print_status_bar(&args, perm_mode, &cwd);
                println!("{}", "──────────────────────────────────────────────────────".cyan().bold());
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
    prompt: &str,
    args: &Cli,
    perm_system: Arc<TerminalPermissionSystem>,
    renderer: &mut TerminalRenderer,
) -> Result<(), Box<dyn std::error::Error>> {
    let (event_tx, mut event_rx) = mpsc::channel::<AgentEvent>(64);

    let prompt_owned = prompt.to_string();
    let is_mock = args.mock;

    let mut agent_task = tokio::spawn(async move {
        if is_mock {
            mock::run_mock_turn(&prompt_owned, event_tx, perm_system.as_ref()).await
        } else {
            // eta_core::agent::run(&prompt_owned, event_tx, perm_system).await
            mock::run_mock_turn(&prompt_owned, event_tx, perm_system.as_ref()).await
        }
    });

    loop {
        tokio::select! {
            Some(event) = event_rx.recv() => {
                renderer.handle_event(&event);
            }
            _ = tokio::signal::ctrl_c() => {
                println!("\n{}", "⚠ Received interrupt signal (Ctrl+C). Aborting...".yellow().bold());
                agent_task.abort();
                break;
            }
            res = &mut agent_task => {
                while let Ok(event) = event_rx.try_recv() {
                    renderer.handle_event(&event);
                }
                match res {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => eprintln!("{} Agent error: {}", "✗".red(), e),
                    Err(_) => println!("{}", "Turn aborted.".dimmed()),
                }
                break;
            }
        }
    }

    Ok(())
}

fn print_status_bar(args: &Cli, perm_mode: Permissions, cwd: &std::path::Path) {
    println!("  {}   {}", "Model:".bold(), args.model.green());
    println!("  {}   {:?}", "Policy:".bold(), perm_mode);
    println!("  {}     {}", "Cwd:".bold(), cwd.display().to_string().dimmed());
    if args.mock {
        println!("  {}    {}", "Mode:".bold(), "Mock".yellow());
    }
}
