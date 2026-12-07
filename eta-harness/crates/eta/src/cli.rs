use clap::{Parser, ValueEnum};
use eta_core::approval::ToolPermissions;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PermissionArg {
    Ask,      // always ask
    AutoEdit, // read and edit
    Yolo,     // all tools
}

impl From<PermissionArg> for ToolPermissions {
    fn from(arg: PermissionArg) -> Self {
        match arg {
            PermissionArg::Ask => ToolPermissions::Ask,
            PermissionArg::AutoEdit => ToolPermissions::AutoEdit,
            PermissionArg::Yolo => ToolPermissions::Yolo,
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "eta",
    version,
    about = "Rust AI agent harness",
    long_about = ""
)]
pub struct Cli {
    #[arg(value_name = "PROMPT")]
    pub prompt: Option<String>,

    #[arg(short, long, default_value = "local")]
    pub model: String,

    #[arg(long, default_value = "http://localhost:8080/v1")]
    pub base_url: String,

    #[arg(short, long, value_enum, default_value_t = PermissionArg::Ask)]
    pub permissions: PermissionArg,

    #[arg(short = 'C', long, value_name = "PATH")]
    pub cwd: Option<PathBuf>,

    #[arg(short, long, default_value_t = false)]
    pub verbose: bool,
}
