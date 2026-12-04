//! [`FileSystem`] adapter backed by `std::fs` + the `trash` crate.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::application::ports::FileSystem;
use crate::domain::models::{FileEntry, FileKind};
use crate::shared::kernel::{Error, Result};

/// Real filesystem adapter.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsAdapter;

impl FsAdapter {
    /// Create the adapter.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl FileSystem for FsAdapter {
    fn list_dir(&self, dir: &Path) -> Result<Vec<FileEntry>> {
        let mut entries = Vec::new();
        for item in fs::read_dir(dir).map_err(|e| map_io(dir, e))? {
            let Ok(item) = item else { continue };
            let path = item.path();
            let Ok(ft) = item.file_type() else { continue };
            let kind = if ft.is_dir() {
                FileKind::Dir
            } else if ft.is_symlink() {
                FileKind::Symlink
            } else if ft.is_file() {
                FileKind::File
            } else {
                FileKind::Other
            };
            // Follow symlinks for size/mtime so links show target metadata.
            let meta = fs::metadata(&path).ok();
            let name = item.file_name().to_string_lossy().into_owned();
            entries.push(FileEntry {
                is_hidden: name.starts_with('.'),
                name,
                path,
                kind,
                size: meta.as_ref().map_or(0, |m| m.len()),
                modified: meta.and_then(|m| m.modified().ok()),
            });
        }
        entries.sort_by_key(|a| a.name.to_lowercase());
        Ok(entries)
    }

    fn create_file(&self, dir: &Path, name: &str) -> Result<()> {
        let path = dir.join(name);
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| map_io(&path, e))?;
        Ok(())
    }

    fn create_dir(&self, dir: &Path, name: &str) -> Result<()> {
        fs::create_dir(dir.join(name)).map_err(|e| map_io(dir, e))
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<()> {
        fs::rename(from, to).map_err(|e| map_io(from, e))
    }

    fn copy_into(&self, from: &Path, to_dir: &Path) -> Result<()> {
        let dest = to_dir.join(
            from.file_name()
                .ok_or_else(|| Error::FileOp("invalid source name".into()))?,
        );
        copy_recursive(from, &dest)
    }

    fn move_into(&self, from: &Path, to_dir: &Path) -> Result<()> {
        let dest = to_dir.join(
            from.file_name()
                .ok_or_else(|| Error::FileOp("invalid source name".into()))?,
        );
        match fs::rename(from, &dest) {
            Ok(()) => Ok(()),
            Err(_) => {
                // Cross-device move: copy then trash the original.
                copy_recursive(from, &dest)?;
                trash::delete_all([from]).map_err(|e| Error::FileOp(e.to_string()))?;
                Ok(())
            }
        }
    }

    fn delete(&self, paths: &[PathBuf]) -> Result<()> {
        trash::delete_all(paths.iter()).map_err(|e| Error::FileOp(e.to_string()))
    }

    fn exists(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }
}

fn copy_recursive(from: &Path, to: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(from).map_err(|e| map_io(from, e))?;
    if meta.is_dir() {
        fs::create_dir_all(to).map_err(|e| map_io(to, e))?;
        for item in fs::read_dir(from).map_err(|e| map_io(from, e))? {
            let item = item.map_err(|e| map_io(from, e))?;
            copy_recursive(&item.path(), &to.join(item.file_name()))?;
        }
        Ok(())
    } else if meta.file_type().is_symlink() {
        let target = fs::read_link(from).map_err(|e| map_io(from, e))?;
        create_symlink(&target, to)
    } else {
        fs::copy(from, to).map_err(|e| map_io(from, e))?;
        Ok(())
    }
}

#[cfg(unix)]
fn create_symlink(target: &Path, link: &Path) -> Result<()> {
    std::os::unix::fs::symlink(target, link).map_err(|e| map_io(link, e))
}

#[cfg(windows)]
fn create_symlink(target: &Path, link: &Path) -> Result<()> {
    if target.is_dir() {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    }
    .map_err(|e| map_io(link, e))
}

#[cfg(not(any(unix, windows)))]
fn create_symlink(_target: &Path, _link: &Path) -> Result<()> {
    Err(Error::System(
        "symlinks unsupported on this platform".into(),
    ))
}

fn map_io(path: &Path, err: io::Error) -> Error {
    match err.kind() {
        io::ErrorKind::NotFound => Error::NotFound(path.to_path_buf()),
        io::ErrorKind::PermissionDenied => Error::PermissionDenied(path.to_path_buf()),
        _ => Error::Io(err),
    }
}
