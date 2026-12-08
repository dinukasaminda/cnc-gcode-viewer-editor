//! Robot lab: reload a robot folder or `.dhx` project when its files change,
//! so text edits show up live. A failed reload keeps the last good robot.
use super::{Job, Loaded, RobotLab};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const INTERVAL: Duration = Duration::from_secs(1);
const MAX_ENTRIES: usize = 2000;
const MAX_DEPTH: usize = 6;

pub(in crate::app) struct Watch {
    pub auto: bool,
    root: Option<PathBuf>,
    stamp: Option<u64>,
    checked: Option<Instant>,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            auto: true,
            root: None,
            stamp: None,
            checked: None,
        }
    }
}

/// A fingerprint of every file's name, size and modification time, apart
/// from the generated `cache` folder.
pub(super) fn stamp(root: &Path) -> Option<u64> {
    let mut entries = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        for entry in std::fs::read_dir(&dir).ok()?.flatten() {
            if entries.len() >= MAX_ENTRIES {
                break;
            }
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
                continue;
            };
            // Generated meshes (`cache/`) are written by loading itself.
            if meta.is_dir() && depth == 0 && entry.file_name() == "cache" {
                continue;
            }
            if meta.is_dir() && depth < MAX_DEPTH {
                stack.push((entry.path(), depth + 1));
            } else if meta.is_file() {
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_nanos());
                entries.push((entry.path(), meta.len(), modified));
            }
        }
    }
    entries.sort();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    entries.hash(&mut hasher);
    Some(hasher.finish())
}

impl Watch {
    /// Starts watching `root` (a robot folder or project), from its current state.
    pub fn start(&mut self, root: &Path) {
        let root = if root.is_file() {
            root.parent().unwrap_or(root).to_path_buf()
        } else {
            root.to_path_buf()
        };
        self.stamp = stamp(&root);
        self.root = Some(root);
        self.checked = Some(Instant::now());
    }

    pub fn watching(&self) -> bool {
        self.auto && self.root.is_some()
    }
}

/// Checks the watched folder about once a second and reloads on change.
pub(super) fn tick(lab: &mut RobotLab) {
    if !lab.watch.watching() || lab.busy() {
        return;
    }
    if lab.watch.checked.is_some_and(|t| t.elapsed() < INTERVAL) {
        return;
    }
    lab.watch.checked = Some(Instant::now());
    let Some(root) = lab.watch.root.clone() else {
        return;
    };
    let now = stamp(&root);
    if now == lab.watch.stamp {
        return;
    }
    lab.watch.stamp = now;
    let path = PathBuf::from(lab.folder_path.trim());
    lab.spawn("reloading robot", move |_| {
        Ok(Job::Reloaded(Box::new(Loaded::from_path(&path)?)))
    });
}
