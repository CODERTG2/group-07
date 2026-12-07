use colored::*;
use inquire::Text;
use std::io::{self, Write};

pub enum ReplAction {
    Prompt(String),
    Clear,
    Status,
    Exit,
    Handled,
}

pub struct Repl;

impl Repl {
    pub fn prompt() -> Result<ReplAction, Box<dyn std::error::Error>> {
        let prompt_symbol = "eta ❯ ".green().bold().to_string();

        let input = Text::new(&prompt_symbol).prompt();

        match input {
            Ok(line) => {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    return Ok(ReplAction::Handled);
                }

                if trimmed.starts_with('/') {
                    let cmd = trimmed.to_lowercase();
                    match cmd.as_str() {
                        "/exit" | "/quit" | "/q" => {
                            println!("Exiting eta. Goodbye!");
                            return Ok(ReplAction::Exit);
                        }
                        "/clear" | "/cls" => {
                            return Ok(ReplAction::Clear);
                        }
                        "/status" | "/info" => {
                            return Ok(ReplAction::Status);
                        }
                        "/help" | "/h" => {
                            Self::print_help();
                            return Ok(ReplAction::Handled);
                        }
                        _ => {
                            println!(
                                "{} Unknown command: {}. Type /help for options.",
                                "!".yellow(),
                                trimmed
                            );
                            return Ok(ReplAction::Handled);
                        }
                    }
                }

                Ok(ReplAction::Prompt(trimmed.to_string()))
            }
            Err(inquire::InquireError::OperationCanceled)
            | Err(inquire::InquireError::OperationInterrupted) => {
                println!("\nSession terminated.");
                Ok(ReplAction::Exit)
            }
            Err(e) => Err(Box::new(e)),
        }
    }

    pub fn clear_screen() {
        print!("\x1B[2J\x1B[3J\x1B[H");
        let _ = io::stdout().flush();

        #[cfg(unix)]
        {
            let _ = std::process::Command::new("clear").status();
        }
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("cmd")
                .args(["/c", "cls"])
                .status();
        }
    }
    
    pub fn print_help() {
        println!();
        println!(
            "{}",
            "── Eta Commands ──────────────────────────────────────"
                .cyan()
                .bold()
        );
        println!("  {}            Show this help menu", "/help".bold());
        println!(
            "  {}           Clear screen, scrollback buffer, and conversation history",
            "/clear".bold()
        );
        println!(
            "  {}          Show current session status & settings",
            "/status".bold()
        );
        println!("  {}            Exit the session", "/exit".bold());
        println!("  {}     Cancel current running turn", "Ctrl+C".bold());
        println!(
            "{}",
            "──────────────────────────────────────────────────────"
                .cyan()
                .bold()
        );
        println!();
    }
}
