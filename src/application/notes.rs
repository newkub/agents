//! Notes use case — wraps the `NotesOps` port.

use std::path::{Path, PathBuf};

use super::ports::NotesOps;

/// Notes operations facade.
pub struct NotesUseCase<A: NotesOps> {
    adapter: A,
}

impl<A: NotesOps> NotesUseCase<A> {
    /// Wrap an adapter.
    pub fn new(adapter: A) -> Self {
        Self { adapter }
    }

    /// `(name, path, size)` rows.
    pub fn list(&self) -> Vec<(String, PathBuf, u64)> {
        self.adapter.list()
    }

    /// Note content.
    pub fn read(&self, path: &Path) -> String {
        self.adapter.read(path)
    }

    /// Create `<name>.md`.
    pub fn create(&self, name: &str) -> PathBuf {
        self.adapter.create(name)
    }

    /// Delete note.
    pub fn delete(&self, path: &Path) -> std::io::Result<()> {
        self.adapter.delete(path)
    }
}
