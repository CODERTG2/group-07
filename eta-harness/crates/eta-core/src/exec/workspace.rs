use crate::tool::ToolError;
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

pub struct Workspace {
    root: PathBuf,
    alias: Option<String>,
}

impl Workspace {
    pub fn new(root: impl AsRef<Path>, alias: Option<String>) -> std::io::Result<Self> {
        let root = dunce::canonicalize(root)?;

        Ok(Self { root, alias })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn alias(&self) -> Option<&str> {
        self.alias.as_deref()
    }

    fn candidate(&self, path: &str) -> PathBuf {
        let copy = path.replace("\\", "/");

        if let Some(alias) = &self.alias
            && Path::new(&copy).starts_with(alias)
        {
            return self.root.join(copy[alias.len()..].trim_start_matches('/'));
        }

        self.root.join(path)
    }

    pub fn resolve_read(&self, path: &str) -> Result<PathBuf, ToolError> {
        let pt = self.candidate(path);

        let res = dunce::canonicalize(&pt).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                ToolError::Invalid(format!("no such file or directory: {path}"))
            }
            _ => ToolError::Invalid(format!("{path}: {e}")),
        })?;

        if !res.starts_with(&self.root) {
            return Err(ToolError::Invalid(format!(
                "path is outside the workspace: {path}"
            )));
        }

        Ok(res)
    }

    pub fn resolve_write(&self, path: &str) -> Result<PathBuf, ToolError> {
        let pt = self.candidate(path);

        let res = if fs::symlink_metadata(&pt).is_ok() {
            dunce::canonicalize(&pt).map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => {
                    ToolError::Invalid(format!("path is outside the workspace: {path}"))
                }
                _ => ToolError::Invalid(format!("{path}: {e}")),
            })?
        } else {
            let ex = pt
                .ancestors()
                .find(|i| fs::symlink_metadata(i).is_ok())
                .ok_or_else(|| {
                    ToolError::Invalid(format!("path is outside the workspace: {path}"))
                })?;

            let dn = dunce::canonicalize(ex).map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => {
                    ToolError::Invalid(format!("path is outside the workspace: {path}"))
                }
                _ => ToolError::Invalid(format!("{path}: {e}")),
            })?;

            let t = pt.strip_prefix(ex).map_err(|_| {
                ToolError::Invalid(format!("path is outside the workspace: {path}"))
            })?;

            if !t
                .components()
                .all(|i| matches!(i, Component::Normal(_) | Component::CurDir))
            {
                return Err(ToolError::Invalid(format!(
                    "path is outside the workspace: {path}"
                )));
            }

            dn.join(t)
        };

        if let Ok(fb) = res.strip_prefix(&self.root) {
            for c in fb.components() {
                let name = c.as_os_str().to_string_lossy();

                for i in [".git", ".eta"] {
                    let j = if cfg!(any(windows, target_os = "macos")) {
                        name.eq_ignore_ascii_case(i)
                    } else {
                        name == i
                    };

                    if j {
                        return Err(ToolError::Invalid(format!(
                            "writing inside {i}/ is not allowed: {path}"
                        )));
                    }
                }
            }
        }

        if !res.starts_with(&self.root) {
            return Err(ToolError::Invalid(format!(
                "path is outside the workspace: {path}"
            )));
        }

        Ok(res)
    }

    pub fn display_path(&self, abs: &Path) -> String {
        match abs.strip_prefix(&self.root) {
            Ok(i) => i
                .components()
                .map(|j| j.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/"),
            Err(_) => abs.display().to_string(),
        }
    }
}
