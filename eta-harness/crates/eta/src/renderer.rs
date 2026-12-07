use colored::*;
use eta_core::event::{AgentEvent, TurnOutcome};
use std::io::{self, Write};

pub struct TerminalRenderer {
    in_reasoning: bool,
    verbose: bool,
}

impl TerminalRenderer {
    pub fn new(verbose: bool) -> Self {
        Self {
            in_reasoning: false,
            verbose,
        }
    }

    fn end_reasoning_if_active(&mut self) {
        if self.in_reasoning {
            println!(
                "\n{}",
                "╰──────────────────────────────────────".bright_black()
            );
            self.in_reasoning = false;
        }
    }

    pub fn handle_event(&mut self, event: &AgentEvent) {
        match event {
            AgentEvent::TurnStart => {
                self.in_reasoning = false;
                if self.verbose {
                    println!("{}", "── Turn Started ─────────────────────────".dimmed());
                }
            }

            AgentEvent::Reasoning { content } => {
                if !self.in_reasoning {
                    println!("\n{}", "╭─ Thinking...".bright_black().italic());
                    self.in_reasoning = true;
                }
                print!("{}", content.bright_black());
                let _ = io::stdout().flush();
            }

            AgentEvent::Text { content } => {
                self.end_reasoning_if_active();
                print!("{}", content);
                let _ = io::stdout().flush();
            }

            AgentEvent::ToolCallReady {
                id: _,
                name,
                arguments,
            } => {
                self.end_reasoning_if_active();
                println!();
                println!("{} {}", "⚡ Tool Call:".cyan().bold(), name.bold());

                if let Ok(val) = serde_json::from_str::<serde_json::Value>(arguments) {
                    if let Ok(pretty) = serde_json::to_string_pretty(&val) {
                        for line in pretty.lines() {
                            println!("   {} {}", "│".dimmed(), line.dimmed());
                        }
                    } else {
                        println!("   {} {}", "args:".dimmed(), arguments);
                    }
                } else {
                    println!("   {} {}", "args:".dimmed(), arguments);
                }
            }

            AgentEvent::ToolResult {
                name,
                result,
                is_error,
                time_elapsed,
                display,
                ..
            } => {
                let badge = if *is_error {
                    "✗ FAILED".red().bold()
                } else {
                    "✓ DONE".green().bold()
                };

                println!("   {} {} ({}ms)", badge, name, time_elapsed);

                let output = display.as_deref().unwrap_or(result);
                if !output.trim().is_empty() {
                    let max_lines = 12;
                    let lines: Vec<&str> = output.lines().collect();
                    for line in lines.iter().take(max_lines) {
                        println!("     │ {}", line.dimmed());
                    }
                    if lines.len() > max_lines {
                        let omitted = lines.len() - max_lines;
                        println!(
                            "     │ {}",
                            format!("[... omitted {} lines ...]", omitted)
                                .italic()
                                .dimmed()
                        );
                    }
                }
            }

            AgentEvent::Notice { message } => {
                println!("{} {}", "ℹ".blue().bold(), message);
            }

            AgentEvent::Reattempt {
                attempt,
                max,
                reason,
            } => {
                println!(
                    "{} Retrying ({}/{}): {}",
                    "↻".yellow().bold(),
                    attempt,
                    max,
                    reason
                );
            }

            AgentEvent::MessageAppended { message } => {
                if self.verbose {
                    println!("{} Appended {:?}", "•".dimmed(), message);
                }
            }

            AgentEvent::TurnEnd {
                outcome,
                usage,
                context_tokens,
                steps,
            } => {
                self.end_reasoning_if_active();
                println!();

                match outcome {
                    TurnOutcome::Success => {
                        let in_tok = usage.input_tokens.unwrap_or(0);
                        let out_tok = usage.output_tokens.unwrap_or(0);
                        let ctx_str = context_tokens
                            .map(|c| format!(" | Context: {} tokens", c))
                            .unwrap_or_default();

                        println!(
                            "{}",
                            format!(
                                "✓ Completed in {} step(s) [Tokens: {} in / {} out{}]",
                                steps, in_tok, out_tok, ctx_str
                            )
                            .dimmed()
                        );
                    }
                    TurnOutcome::Failure { kind, message } => {
                        eprintln!("{} Error [{}]: {}", "✗".red().bold(), kind.bold(), message);
                    }
                    TurnOutcome::Cancelled => {
                        println!("{}", "⚠ Turn cancelled by user.".yellow());
                    }
                    TurnOutcome::StepLimit => {
                        println!("{}", "⚠ Turn halted: Maximum step limit reached.".yellow());
                    }
                }
                println!();
            }
        }
    }
}
