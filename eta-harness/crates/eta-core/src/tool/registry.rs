use crate::provider::ToolSpec;
use crate::tool::Tool;
use std::sync::Arc;

pub struct ToolRegistry {
    tools: Vec<(Arc<dyn Tool>, jsonschema::Validator)>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RegistryError {
    #[error("invalid tool name `{0}` (allowed: letters, digits, _ and -, at most 64 characters)")]
    InvalidName(String),
    #[error("tool named `{0}` already exists")]
    Duplicate(String),
    #[error("invalid schema")]
    InvalidSchema { name: String, message: String },
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self { tools: Vec::new() }
    }

    pub fn register(&mut self, tool: Arc<dyn Tool>) -> Result<(), RegistryError> {
        let name = tool.name();
        let valid_chars = name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');

        if !valid_chars || name.len() > 64 || name.is_empty() {
            return Err(RegistryError::InvalidName(name.into()));
        }

        if self.names().contains(&name.to_string()) {
            return Err(RegistryError::Duplicate(name.into()));
        }

        self.tools.push((
            tool.clone(),
            jsonschema::Validator::new(tool.parameters()).map_err(|e| {
                RegistryError::InvalidSchema {
                    name: name.to_string(),
                    message: e.to_string(),
                }
            })?,
        ));

        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&(Arc<dyn Tool>, jsonschema::Validator)> {
        self.tools.iter().find(|(t, _)| t.name() == name)
    }

    // validate arguments before a tool call
    pub fn validate(&self, name: &str, args: &serde_json::Value) -> Result<(), Vec<String>> {
        if let Some((_, validator)) = self.get(name) {
            let res = validator.validate(args);

            if res.is_ok() {
                return Ok(());
            } else {
                let errors = validator.iter_errors(args).map(|e| e.to_string()).collect();
                return Err(errors);
            }
        }

        Err(vec!["Tool not found".into()])
    }

    pub fn specs(&self) -> Vec<ToolSpec> {
        self.tools
            .iter()
            .map(|(t, _)| ToolSpec {
                name: t.name().to_string(),
                desc: t.desc().to_string(),
                parameters: t.parameters().clone(),
            })
            .collect()
    }

    pub fn names(&self) -> Vec<String> {
        self.tools
            .iter()
            .map(|(t, _)| t.name().to_string())
            .collect()
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}
