use async_trait::async_trait;
use colored::*;
use eta_core::approval::{ApprovalRequest, ApprovalSystem, Decision};
use inquire::{Select, Text};

pub struct TerminalPermissionSystem;

impl TerminalPermissionSystem {
    pub fn new() -> Self {
        Self
    }
}

impl Default for TerminalPermissionSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ApprovalSystem for TerminalPermissionSystem {
    async fn decide(&self, request: &ApprovalRequest) -> Decision {
        println!();
        println!(
            "{}",
            "── Action Requires Authorization ─────────────────────"
                .yellow()
                .bold()
        );
        println!("  {}     {}", "Tool:".bold(), request.tool.cyan().bold());
        println!("  {}     {:?}", "Kind:".bold(), request.kind);
        println!("  {}   {:?}", "Origin:".bold(), request.origin);

        if let Some(summary) = &request.summary {
            println!("  {}  {}", "Summary:".bold(), summary);
        }

        if let Some(preview) = &request.preview {
            println!("\n  {}:", "Preview / Diff".bold());
            for line in preview.lines() {
                if line.starts_with('+') {
                    println!("    {}", line.green());
                } else if line.starts_with('-') {
                    println!("    {}", line.red());
                } else {
                    println!("    {}", line.dimmed());
                }
            }
            println!();
        } else {
            let pretty_args = serde_json::to_string_pretty(&request.args)
                .unwrap_or_else(|_| request.args.to_string());
            println!("  {}:", "Arguments".bold());
            for line in pretty_args.lines() {
                println!("    {}", line.dimmed());
            }
        }
        println!(
            "{}",
            "──────────────────────────────────────────────────────"
                .yellow()
                .bold()
        );

        let options = vec![
            "Allow once",
            "Always allow for this session",
            "Deny with feedback",
            "Deny",
        ];

        let choice = tokio::task::spawn_blocking(move || {
            Select::new("Authorize this tool call?", options).prompt()
        })
        .await
        .unwrap_or(Ok("Deny"));

        match choice {
            Ok("Allow once") => {
                println!("{}", "  ✓ Authorized once".green());
                Decision::Allow
            }
            Ok("Always allow for this session") => {
                println!(
                    "{}",
                    "  ✓ Always authorized for this session".green().bold()
                );
                Decision::AlwaysAllow
            }
            Ok("Deny with feedback") => {
                let reason = tokio::task::spawn_blocking(|| {
                    Text::new("Reason for denial (sent back to agent):").prompt()
                })
                .await
                .ok()
                .and_then(|r| r.ok())
                .filter(|s| !s.trim().is_empty());

                println!("{}", "  ✗ Denied with feedback".red());
                Decision::Deny { reason }
            }
            _ => {
                println!("{}", "  ✗ Denied".red());
                Decision::Deny {
                    reason: Some("Operation denied by user".to_string()),
                }
            }
        }
    }
}
