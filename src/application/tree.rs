//! Lazy directory tree for the sidebar pane.
//!
//! The tree is rooted at the filesystem root and loads children on demand
//! through the [`FileSystem`] port. Expansion state and loaded children are
//! cached so navigating the main pane does not collapse the tree.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::application::ports::FileSystem;
use crate::shared::kernel::Result;

/// One flattened row ready for rendering.
#[derive(Debug, Clone)]
pub struct Row {
    /// Display name.
    pub name: String,
    /// Absolute path of the directory.
    pub path: PathBuf,
    /// Nesting depth (0 = direct child of root).
    pub depth: usize,
    /// Whether the node is expanded.
    pub expanded: bool,
}

#[derive(Debug)]
struct Node {
    name: String,
    path: PathBuf,
}

/// Lazy-loading directory tree.
pub struct DirTree<F: FileSystem> {
    fs: F,
    /// dir path → sorted child directory nodes (loaded on demand).
    cache: HashMap<PathBuf, Vec<Node>>,
    expanded: HashSet<PathBuf>,
}

impl<F: FileSystem> DirTree<F> {
    /// Create an empty tree backed by `fs`.
    pub fn new(fs: F) -> Self {
        Self {
            fs,
            cache: HashMap::new(),
            expanded: HashSet::new(),
        }
    }

    /// Flattened visible rows under `root`, loading directories lazily.
    /// `show_hidden` controls whether dot-directories appear.
    pub fn rows(&mut self, root: &Path, show_hidden: bool) -> Result<Vec<Row>> {
        let mut rows = Vec::new();
        self.walk(root, 0, show_hidden, &mut rows)?;
        Ok(rows)
    }

    /// Toggle expansion of `path`; expanding loads children lazily on the
    /// next [`Self::rows`] call.
    pub fn toggle(&mut self, path: &Path) {
        if !self.expanded.remove(path) {
            self.expanded.insert(path.to_path_buf());
        }
    }

    /// Collapse every expanded node (caller re-expands ancestors via
    /// [`Self::expand_ancestors`] if needed).
    pub fn collapse_all(&mut self) {
        self.expanded.clear();
    }

    /// Whether `path` is expanded.
    #[must_use]
    pub fn is_expanded(&self, path: &Path) -> bool {
        self.expanded.contains(path)
    }

    /// Expand every ancestor of `path` (inclusive of parents, exclusive of
    /// `path` itself) so `path` is reachable in the flattened view.
    pub fn expand_ancestors(&mut self, path: &Path) {
        for ancestor in path.ancestors().skip(1) {
            if ancestor.as_os_str().is_empty() {
                break;
            }
            self.expanded.insert(ancestor.to_path_buf());
        }
    }

    /// Invalidate the cache entry for `path` (call after file ops).
    pub fn invalidate(&mut self, path: &Path) {
        self.cache.remove(path);
    }

    /// Drop all cached children — call when `show_hidden` toggles.
    pub fn clear(&mut self) {
        self.cache.clear();
    }

    fn children(&mut self, dir: &Path, show_hidden: bool) -> Result<&[Node]> {
        if !self.cache.contains_key(dir) {
            let entries = self.fs.list_dir(dir)?;
            let nodes: Vec<Node> = entries
                .into_iter()
                .filter(|e| e.is_dir() && (show_hidden || !e.is_hidden))
                .map(|e| Node {
                    name: e.name,
                    path: e.path,
                })
                .collect();
            self.cache.insert(dir.to_path_buf(), nodes);
        }
        Ok(self.cache.get(dir).map(Vec::as_slice).unwrap_or(&[]))
    }

    fn walk(
        &mut self,
        dir: &Path,
        depth: usize,
        show_hidden: bool,
        rows: &mut Vec<Row>,
    ) -> Result<()> {
        // Borrow split: collect child nodes first, then recurse.
        let children: Vec<Node> = self
            .children(dir, show_hidden)?
            .iter()
            .map(|n| Node {
                name: n.name.clone(),
                path: n.path.clone(),
            })
            .collect();
        for node in children {
            let expanded = self.expanded.contains(&node.path);
            rows.push(Row {
                name: node.name.clone(),
                path: node.path.clone(),
                depth,
                expanded,
            });
            if expanded {
                self.walk(&node.path, depth + 1, show_hidden, rows)?;
            }
        }
        Ok(())
    }
}

/// Filesystem root for `path` — last ancestor (`D:\` on Windows, `/` on Unix).
#[must_use]
pub fn fs_root(path: &Path) -> PathBuf {
    path.ancestors()
        .last()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| path.to_path_buf())
}
