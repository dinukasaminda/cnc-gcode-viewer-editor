//! The one folder an MCP client may read and write.
//!
//! Every path an agent supplies is resolved inside the workspace root: inputs
//! must exist there after resolving symbolic links; outputs must be new paths
//! whose existing parent lies there. Nothing outside the root is read, and no
//! existing file or folder is ever replaced.
use crate::ToolError;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Workspace {
    root: PathBuf,
    read_only: bool,
}

impl Workspace {
    /// Opens `root`, creating that one folder if it is missing.
    pub fn open(root: &Path, read_only: bool) -> std::io::Result<Self> {
        if !root.exists() && !read_only {
            std::fs::create_dir(root)?;
        }
        let root = std::fs::canonicalize(root)?;
        if !root.is_dir() {
            return Err(std::io::Error::other("workspace must be a folder"));
        }
        Ok(Self { root, read_only })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn read_only(&self) -> bool {
        self.read_only
    }

    fn join(&self, path: &str) -> Result<PathBuf, ToolError> {
        if path.trim().is_empty() || path.len() > 1024 || path.contains('\0') {
            return Err(ToolError::InvalidInput(
                "path must be 1–1024 characters".into(),
            ));
        }
        let path = Path::new(path);
        if path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
        {
            return Err(ToolError::UnauthorizedPath(
                "paths may not contain '..'".into(),
            ));
        }
        Ok(self.root.join(path))
    }

    fn inside(&self, path: &Path, shown: &str) -> Result<(), ToolError> {
        if path.starts_with(&self.root) {
            Ok(())
        } else {
            Err(ToolError::UnauthorizedPath(format!(
                "{shown} is outside the workspace"
            )))
        }
    }

    /// An existing file or folder inside the workspace.
    pub fn input(&self, path: &str) -> Result<PathBuf, ToolError> {
        let joined = self.join(path)?;
        let resolved = std::fs::canonicalize(&joined)
            .map_err(|_| ToolError::NotFound(format!("{path} does not exist in the workspace")))?;
        self.inside(&resolved, path)?;
        Ok(resolved)
    }

    /// A new path inside the workspace whose parent folder exists.
    pub fn output(&self, path: &str) -> Result<PathBuf, ToolError> {
        if self.read_only {
            return Err(ToolError::UnauthorizedPath(
                "the server was started read-only".into(),
            ));
        }
        let joined = self.join(path)?;
        let name = joined
            .file_name()
            .ok_or_else(|| ToolError::InvalidInput(format!("{path} needs a file name")))?
            .to_owned();
        let parent = joined.parent().unwrap_or(&self.root);
        let parent = std::fs::canonicalize(parent)
            .map_err(|_| ToolError::NotFound(format!("the folder for {path} does not exist")))?;
        self.inside(&parent, path)?;
        let target = parent.join(name);
        if std::fs::symlink_metadata(&target).is_ok() {
            return Err(ToolError::InvalidInput(format!(
                "{path} already exists; choose a new name (nothing is overwritten)"
            )));
        }
        Ok(target)
    }

    /// Path shown to the client, relative to the workspace root.
    pub fn show(&self, path: &Path) -> String {
        let relative = path.strip_prefix(&self.root).unwrap_or(path);
        let text = relative.to_string_lossy().replace('\\', "/");
        if text.is_empty() {
            ".".into()
        } else {
            text
        }
    }
}
