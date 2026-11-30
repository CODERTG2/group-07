use clap::{Parser, ValueEnum};
use eta_core::approval::Permissions;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PermissionArg {
    Ask, // always ask
    AutoEdit, // read and edit
    Yolo, // all tools
}

impl From<PermissionArg> for Permissions {
    fn from(arg: PermissionArg) -> Self {
        match arg {
            PermissionArg::Ask => Permissions::Ask,
            PermissionArg::AutoEdit => Permissions::AutoEdit,
            PermissionArg::Yolo => Permissions::Yolo,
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

    #[arg(short, long, default_value = "claude-4.6-sonnet")]
    pub model: String,

    #[arg(short, long, value_enum, default_value_t = PermissionArg::Ask)]
    pub permissions: PermissionArg,

    #[arg(short = 'C', long, value_name = "PATH")]
    pub cwd: Option<PathBuf>,

    #[arg(long, default_value_t = false)]
    pub mock: bool,

    #[arg(short, long, default_value_t = false)]
    pub verbose: bool,
}
