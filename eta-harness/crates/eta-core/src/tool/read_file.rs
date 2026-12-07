use crate::tool::{Tool, ToolContext, ToolError, ToolKind, ToolOutput};
use serde_json::json;

pub struct ReadFileTool {
    parameters: serde_json::Value,
}

impl ReadFileTool {
    pub fn new() -> Self {
        Self {
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "offset" : {"type": "integer", "minimum" : 1},
                    "limit" : {"type": "integer", "minimum" : 1},
                },
                "required" : ["path"]
            }),
        }
    }
}

impl Default for ReadFileTool {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl Tool for ReadFileTool {
    fn name(&self) -> &str {
        "read_file"
    }

    fn desc(&self) -> &str {
        "Read a UTF-8 text file from the workspace. Each line is prefixed with its line number and a tab \
         (`     1\t`); the prefixes are not part of the file. Large files are returned in pages; use \
        `offset` (first line, 1-based) and `limit` (number of lines) to read more."
    }

    fn parameters(&self) -> &serde_json::Value {
        &self.parameters
    }

    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }

    fn describe_call(&self, args: &serde_json::Value) -> Option<String> {
        args["path"].as_str().map(String::from)
    }

    async fn call(
        &self,
        args: serde_json::Value,
        context: &ToolContext,
    ) -> Result<ToolOutput, ToolError> {
        let path = args["path"]
            .as_str()
            .ok_or_else(|| ToolError::Invalid("missing path".into()))?;
        let offset = args["offset"].as_u64().unwrap_or(1) as usize;
        let limit = args["limit"].as_u64().unwrap_or(2000) as usize;
        // absolute path
        let abs = context.workspace.resolve_read(path)?;

        if abs.is_dir() {
            return Err(ToolError::Invalid(format!("{path} is a directory")));
        }

        let bytes = std::fs::read(&abs).map_err(|e| ToolError::Invalid(format!("{path}: {e}")))?;

        if bytes.iter().take(8192).any(|&b| b == 0) {
            return Err(ToolError::Invalid(format!("{path} is a binary file")));
        }

        let text = String::from_utf8(bytes)
            .map_err(|_| ToolError::Invalid(format!("{path} is not UTF-8")))?;

        if text.is_empty() {
            return Ok(ToolOutput {
                output: "(empty file)".into(),
                is_error: false,
                display: None,
            });
        }

        let lines: Vec<&str> = text.lines().collect();
        let cnt = lines.len();

        if offset > cnt {
            return Err(ToolError::Invalid(format!(
                "offset {offset} is past the end of the file ({cnt} lines)"
            )));
        }

        let mut output = String::new();
        let mut last = 0;

        for i in offset..=(offset + limit - 1).min(cnt) {
            let line = lines[i - 1];

            let formatted = if line.chars().count() > 2000 {
                format!(
                    "{:>6}\t{}\n",
                    i,
                    line.chars().take(2000).collect::<String>() + "… [line truncated]"
                )
            } else {
                format!("{:>6}\t{}\n", i, line)
            };

            if output.len() + formatted.len() > context.max_output_bytes.saturating_sub(100) {
                break;
            }

            output.push_str(&formatted);
            last = i;
        }

        if last < cnt {
            output.push_str(&format!(
                "[showing lines {offset}-{last} of {cnt}; use offset={} to continue]\n",
                last + 1
            ));
        }

        Ok(ToolOutput {
            output,
            is_error: false,
            display: None,
        })
    }
}
