use std::path::PathBuf;

pub struct Workspace {
    root: PathBuf,
    alias: Option<String>,
}

impl Workspace {
    pub fn new(root: PathBuf, alias: Option<String>) -> Self {
        Self { root, alias }
    }
    
    pub fn root(&self) -> &PathBuf {
        &self.root
    }
    
    pub fn alias(&self) -> Option<&str> {
        self.alias.as_deref()
    }
}
