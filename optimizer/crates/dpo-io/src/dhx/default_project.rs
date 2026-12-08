//! The default robot project (`examples/robots/dhorix_skeleton.dhx`), embedded so
//! the app can create it for people to open and edit.
use crate::{Error, Result};
use std::path::Path;

/// Project name shown when it is opened.
pub const NAME: &str = "Dhorix Skeleton";

/// Every file of the default project: (relative path, text): `project.py`,
/// its part modules, the playground (`world.py`) and the build they generate
/// (`cache/build.json`).
pub const FILES: &[(&str, &str)] = &[
    (
        "project.py",
        include_str!("../../../../examples/robots/dhorix_skeleton.dhx/project.py"),
    ),
    (
        "parts/frame.py",
        include_str!("../../../../examples/robots/dhorix_skeleton.dhx/parts/frame.py"),
    ),
    (
        "parts/head.py",
        include_str!("../../../../examples/robots/dhorix_skeleton.dhx/parts/head.py"),
    ),
    (
        "world.py",
        include_str!("../../../../examples/robots/dhorix_skeleton.dhx/world.py"),
    ),
    (
        "cache/build.json",
        include_str!("../../../../examples/robots/dhorix_skeleton.dhx/cache/build.json"),
    ),
];

/// Writes the default project to a new folder `out`, with the guide.
pub fn write_new(out: &Path) -> Result<()> {
    if out.exists() || out.is_symlink() {
        return Err(Error::Parse(format!("{} already exists", out.display())));
    }
    for (rel, text) in FILES {
        let path = out.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, text)?;
    }
    std::fs::create_dir_all(out.join("docs"))?;
    std::fs::write(out.join("docs/index.html"), super::save::DOCS_HTML)?;
    Ok(())
}
