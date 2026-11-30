use std::sync::Arc;
use crate::tool::Tool;

pub struct ToolRegistry {
    tools: Vec<(Arc<dyn Tool>, jsonschema::Validator)>
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RegistryError {
    #[error("tool not found")]
    ToolNotFound,
    #[error("tool already exists")]
    ToolAlreadyExists,
    #[error("invalid schema")]
    InvalidSchema {name: String, message: String},
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: Vec::new(),
        }
    }
    
    pub fn register(&mut self, _tool: Box<dyn Tool>) -> Result<(), RegistryError> {
        todo!()
    }
    
    pub fn names() -> Vec<String> {
        todo!()
    }
}


