//! `FilesUseCase` — the application service driving the explorer.
//!
//! Owns navigation state (cwd, entries, selection, sort, filter, clipboard)
//! and delegates all I/O to the [`crate::application::ports`] traits.
//! File-operation methods live in [`super::file_ops`].

use std::path::{Path, PathBuf};

use crate::application::ports::{FileSystem, Previewer, SystemOps};
use crate::domain::models::{Clipboard, FileEntry, SortSpec};
use crate::domain::operations;
use crate::shared::kernel::Result;

/// Explorer application service.
pub struct FilesUseCase<F: FileSystem, P: Previewer, S: SystemOps> {
    pub(crate) fs: F,
    pub(crate) previewer: P,
    pub(crate) system: S,
    pub(crate) cwd: PathBuf,
    pub(crate) entries: Vec<FileEntry>,
    /// Index into `entries` of the selected row (unfiltered index space).
    pub(crate) selected: usize,
    pub(crate) filter: String,
    pub(crate) sort: SortSpec,
    pub(crate) show_hidden: bool,
    pub(crate) clipboard: Clipboard,
}

impl<F: FileSystem, P: Previewer, S: SystemOps> FilesUseCase<F, P, S> {
    /// Create the use case rooted at `cwd` (canonicalized when possible).
    pub fn new(cwd: impl AsRef<Path>, fs: F, previewer: P, system: S) -> Result<Self> {
        let cwd = cwd
            .as_ref()
            .canonicalize()
            .unwrap_or_else(|_| cwd.as_ref().to_path_buf());
        let mut uc = Self {
            fs,
            previewer,
            system,
            cwd,
            entries: vec![],
            selected: 0,
            filter: String::new(),
            sort: SortSpec::default(),
            show_hidden: true,
            clipboard: Clipboard::default(),
        };
        uc.reload()?;
        Ok(uc)
    }

    /// Re-read the current directory.
    pub fn reload(&mut self) -> Result<()> {
        let mut entries = self.fs.list_dir(&self.cwd)?;
        entries.retain(|e| self.show_hidden || !e.is_hidden);
        operations::sort_entries(&mut entries, &self.sort);
        self.entries = entries;
        self.clamp_selection();
        Ok(())
    }

    /// Current working directory.
    #[must_use]
    pub fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// All entries in cwd (sorted, hidden already filtered out).
    #[must_use]
    pub fn entries(&self) -> &[FileEntry] {
        &self.entries
    }

    /// Entries matching the active filter, as `(entry, unfiltered_index)`.
    #[must_use]
    pub fn visible(&self) -> Vec<(&FileEntry, usize)> {
        operations::filter_indices(&self.entries, &self.filter)
    }

    /// Currently selected entry, if any.
    #[must_use]
    pub fn selected_entry(&self) -> Option<&FileEntry> {
        self.entries.get(self.selected)
    }

    /// Unfiltered index of the selection.
    #[must_use]
    pub const fn selected_index(&self) -> usize {
        self.selected
    }

    /// Select the entry at unfiltered `index`, if it exists.
    pub fn select_index(&mut self, index: usize) {
        if index < self.entries.len() {
            self.selected = index;
        }
    }

    /// Number of rows currently visible under the filter.
    #[must_use]
    pub fn visible_len(&self) -> usize {
        self.visible().len()
    }

    /// Move selection by `delta` rows inside the *visible* list, wrapping
    /// when `wrap` is set.
    pub fn move_selection(&mut self, delta: isize, wrap: bool) {
        let visible = self.visible();
        if visible.is_empty() {
            return;
        }
        let pos = visible
            .iter()
            .position(|(_, i)| *i == self.selected)
            .unwrap_or(0);
        let next = if wrap {
            (pos as isize + delta).rem_euclid(visible.len() as isize) as usize
        } else {
            (pos as isize + delta).clamp(0, visible.len() as isize - 1) as usize
        };
        self.selected = visible[next].1;
    }

    /// Jump to first/last visible row.
    pub fn jump(&mut self, to_end: bool) {
        let visible = self.visible();
        if let Some((_, idx)) = if to_end {
            visible.last()
        } else {
            visible.first()
        } {
            self.selected = *idx;
        }
    }

    /// Enter the selected directory.
    pub fn navigate_into(&mut self) -> Result<bool> {
        let Some(entry) = self.selected_entry() else {
            return Ok(false);
        };
        if entry.is_dir() {
            self.cwd = entry.path.clone();
            self.filter.clear();
            self.reload()?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Move to the parent directory. Returns `false` at filesystem root.
    pub fn navigate_up(&mut self) -> Result<bool> {
        let Some(parent) = self.cwd.parent().map(Path::to_path_buf) else {
            return Ok(false);
        };
        if parent == self.cwd {
            return Ok(false);
        }
        self.cwd = parent;
        self.filter.clear();
        self.reload()?;
        Ok(true)
    }

    /// Jump straight to `path` (used by breadcrumbs/tree).
    pub fn navigate_to(&mut self, path: impl AsRef<Path>) -> Result<()> {
        self.cwd = path.as_ref().to_path_buf();
        self.filter.clear();
        self.reload()
    }

    /// Set the incremental filter text.
    pub fn set_filter(&mut self, query: &str) {
        self.filter = query.to_string();
        if !self.visible().iter().any(|(_, i)| *i == self.selected) {
            if let Some((_, idx)) = self.visible().first() {
                self.selected = *idx;
            }
        }
    }

    /// Current filter text.
    #[must_use]
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Toggle hidden-file visibility and reload.
    pub fn toggle_hidden(&mut self) -> Result<()> {
        self.show_hidden = !self.show_hidden;
        self.reload()
    }

    /// Whether hidden files are shown.
    #[must_use]
    pub const fn show_hidden(&self) -> bool {
        self.show_hidden
    }

    /// Cycle the sort key.
    pub fn cycle_sort(&mut self) -> Result<()> {
        self.sort.by = self.sort.by.next();
        self.reload()
    }

    /// Flip the sort direction.
    pub fn flip_sort(&mut self) -> Result<()> {
        self.sort.order = self.sort.order.flipped();
        self.reload()
    }

    /// Set sort spec directly (settings apply).
    pub fn set_sort(
        &mut self,
        by: crate::domain::models::SortBy,
        order: crate::domain::models::SortOrder,
    ) -> Result<()> {
        self.sort = SortSpec { by, order };
        self.reload()
    }

    /// Current sort spec.
    #[must_use]
    pub const fn sort(&self) -> SortSpec {
        self.sort
    }

    fn clamp_selection(&mut self) {
        if self.entries.is_empty() {
            self.selected = 0;
        } else {
            self.selected = self.selected.min(self.entries.len() - 1);
        }
    }
}
