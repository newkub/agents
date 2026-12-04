//! Notes store — markdown notes under `<root>/.tui/notes/*.md`.

use std::path::{Path, PathBuf};

/// One note file.
#[derive(Debug, Clone)]
pub struct Note {
    /// Display name (file stem).
    pub name: String,
    /// Full path.
    pub path: PathBuf,
    /// Size in bytes.
    pub size: u64,
}

/// Notes directory manager.
#[derive(Debug)]
pub struct NoteStore {
    dir: PathBuf,
}

impl NoteStore {
    /// Open `<root>/.tui/notes`, creating it.
    #[must_use]
    pub fn load(root: &Path) -> Self {
        let dir = crate::application::paths::tui_dir(root).join("notes");
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    /// List `.md` notes sorted by name.
    #[must_use]
    pub fn list(&self) -> Vec<Note> {
        let mut out = vec![];
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.filter_map(std::result::Result::ok) {
                let p = e.path();
                let is_md = p.extension().map(|x| x == "md").unwrap_or(false);
                if p.is_file() && is_md {
                    out.push(Note {
                        name: p
                            .file_stem()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        size: e.metadata().map(|m| m.len()).unwrap_or(0),
                        path: p,
                    });
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// Read note content (lossy UTF-8, capped 256KB).
    #[must_use]
    pub fn read(&self, note: &Note) -> String {
        std::fs::read(&note.path)
            .map(|b| {
                let cap = b.len().min(256 * 1024);
                String::from_utf8_lossy(&b[..cap]).into_owned()
            })
            .unwrap_or_default()
    }

    /// Create a note; returns its path.
    pub fn create(&self, name: &str) -> PathBuf {
        let safe = name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let path = self.dir.join(format!("{safe}.md"));
        if !path.exists() {
            let _ = std::fs::write(&path, format!("# {safe}\n\n"));
        }
        path
    }

    /// Delete a note file.
    pub fn delete(&self, note: &Note) -> std::io::Result<()> {
        std::fs::remove_file(&note.path)
    }
}

impl crate::application::ports::NotesOps for NoteStore {
    fn list(&self) -> Vec<(String, PathBuf, u64)> {
        self.list()
            .into_iter()
            .map(|n| (n.name, n.path, n.size))
            .collect()
    }
    fn read(&self, path: &Path) -> String {
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.read(&Note {
            name,
            path: path.to_path_buf(),
            size: 0,
        })
    }
    fn create(&self, name: &str) -> PathBuf {
        NoteStore::create(self, name)
    }
    fn delete(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_file(path)
    }
}
