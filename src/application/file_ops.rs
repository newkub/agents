//! File-operation methods on [`FilesUseCase`] — split from `usecase.rs`
//! to keep files under the 250-line rule. Inherent impls may live in any
//! module of the same crate; fields are `pub(crate)` for this reason.

use crate::application::ports::{FileSystem, Preview, Previewer, SystemOps};
use crate::application::usecase::FilesUseCase;
use crate::domain::models::FileEntry;
use crate::domain::operations;
use crate::shared::kernel::{Error, Result};

impl<F: FileSystem, P: Previewer, S: SystemOps> FilesUseCase<F, P, S> {
    /// Yank (copy) or cut the selected entry.
    pub fn yank(&mut self, cut: bool) {
        if let Some(entry) = self.selected_entry() {
            self.clipboard = crate::domain::models::Clipboard {
                paths: vec![entry.path.clone()],
                cut,
            };
        }
    }

    /// Paste clipboard contents into cwd. Cut entries are moved.
    pub fn paste(&mut self) -> Result<usize> {
        if self.clipboard.paths.is_empty() {
            return Ok(0);
        }
        let mut done = 0;
        for src in &self.clipboard.paths {
            let name = src
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let dest = self.cwd.join(&name);
            if dest == *src {
                continue;
            }
            if self.clipboard.cut {
                self.fs.move_into(src, &self.cwd)?;
            } else {
                self.fs.copy_into(src, &self.cwd)?;
            }
            done += 1;
        }
        if self.clipboard.cut {
            self.clipboard.paths.clear();
            self.clipboard.cut = false;
        }
        self.reload()?;
        Ok(done)
    }

    /// Delete (trash) the selected entry after confirmation.
    pub fn delete_selected(&mut self) -> Result<()> {
        let Some(entry) = self.selected_entry() else {
            return Ok(());
        };
        self.fs.delete(std::slice::from_ref(&entry.path))?;
        self.reload()
    }

    /// Delete (trash) many entries at once — bulk select ops.
    pub fn delete_paths(&mut self, paths: &[std::path::PathBuf]) -> Result<usize> {
        if paths.is_empty() {
            return Ok(0);
        }
        self.fs.delete(paths)?;
        self.reload()?;
        Ok(paths.len())
    }

    /// Create a file or directory in cwd.
    pub fn create(&mut self, name: &str, is_dir: bool) -> Result<()> {
        let name = operations::unique_name(&self.cwd, name);
        if is_dir {
            self.fs.create_dir(&self.cwd, &name)?;
        } else {
            self.fs.create_file(&self.cwd, &name)?;
        }
        self.reload()?;
        if let Some(pos) = self.entries.iter().position(|e| e.name == name) {
            self.selected = pos;
        }
        Ok(())
    }

    /// Rename the selected entry.
    pub fn rename_selected(&mut self, new_name: &str) -> Result<()> {
        let Some(entry) = self.selected_entry() else {
            return Err(Error::FileOp("nothing selected".into()));
        };
        if new_name.is_empty() || new_name == entry.name {
            return Ok(());
        }
        let target = self.cwd.join(new_name);
        if self.fs.exists(&target) {
            return Err(Error::FileOp(format!("already exists: {new_name}")));
        }
        self.fs.rename(&entry.path, &target)?;
        self.reload()
    }

    /// Batch-rename `paths` with a pattern (`{name}`/`{stem}`/`{ext}`/`{n}`).
    /// Fails before touching anything on a name collision.
    pub fn rename_batch(&mut self, pattern: &str, paths: &[std::path::PathBuf]) -> Result<usize> {
        let items: Vec<(std::path::PathBuf, String)> = paths
            .iter()
            .filter_map(|p| {
                p.file_name()
                    .map(|n| (p.clone(), n.to_string_lossy().into_owned()))
            })
            .collect();
        if items.is_empty() {
            return Ok(0);
        }
        let plan = operations::rename_plan(pattern, &items);
        for (from, to) in &plan {
            if from != to && self.fs.exists(to) {
                return Err(Error::FileOp(format!(
                    "already exists: {}",
                    to.file_name().unwrap_or_default().to_string_lossy()
                )));
            }
        }
        let mut done = 0;
        for (from, to) in &plan {
            if from == to {
                continue;
            }
            self.fs.rename(from, to)?;
            done += 1;
        }
        self.reload()?;
        Ok(done)
    }

    /// Open the selected entry with the OS default handler.
    pub fn open_selected(&mut self) -> Result<()> {
        let Some(entry) = self.selected_entry() else {
            return Ok(());
        };
        if entry.is_dir() {
            self.navigate_into()?;
        } else {
            self.system.open_path(&entry.path)?;
        }
        Ok(())
    }

    /// Copy the selected entry's path to the system clipboard.
    pub fn copy_path_to_clipboard(&self) -> Result<()> {
        let Some(entry) = self.selected_entry() else {
            return Ok(());
        };
        self.system.copy_text(&entry.path.to_string_lossy())
    }

    /// Preview an arbitrary entry (e.g. tree selection).
    pub fn preview_entry(&self, entry: &FileEntry) -> Result<Preview> {
        self.previewer.preview(entry)
    }

    /// Preview the selected entry.
    pub fn preview_selected(&self) -> Result<Preview> {
        let Some(entry) = self.selected_entry() else {
            return Ok(Preview::Unsupported);
        };
        self.previewer.preview(entry)
    }

    /// Whether the internal clipboard holds anything.
    #[must_use]
    pub fn clipboard_len(&self) -> usize {
        self.clipboard.paths.len()
    }

    /// Whether the clipboard is a cut (move) operation.
    #[must_use]
    pub const fn clipboard_cut(&self) -> bool {
        self.clipboard.cut
    }
}

impl<F: FileSystem, P: Previewer, S: SystemOps> FilesUseCase<F, P, S> {
    /// Content search under the current directory via the system adapter.
    pub fn search_content(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<crate::domain::models::SearchHit>> {
        self.system.content_search(query, &self.cwd, limit)
    }
}
