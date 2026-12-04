//! Domain models for the file explorer.

use std::path::PathBuf;
use std::time::SystemTime;

/// Coarse classification of a directory entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// Directory.
    Dir,
    /// Regular file.
    File,
    /// Symbolic link.
    Symlink,
    /// Anything else (socket, device, ...).
    Other,
}

impl FileKind {
    /// Stable rank used for `SortBy::Kind` — dirs first.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Dir => 0,
            Self::File => 1,
            Self::Symlink => 2,
            Self::Other => 3,
        }
    }
}

/// A single directory entry — the core domain entity.
#[derive(Debug, Clone)]
pub struct FileEntry {
    /// File name (not the full path).
    pub name: String,
    /// Absolute or relative path to the entry.
    pub path: PathBuf,
    /// Entry classification.
    pub kind: FileKind,
    /// Size in bytes (0 for directories).
    pub size: u64,
    /// Last modification time, when available.
    pub modified: Option<SystemTime>,
    /// Name starts with `.`.
    pub is_hidden: bool,
}

impl FileEntry {
    /// Whether this entry is a directory.
    #[must_use]
    pub fn is_dir(&self) -> bool {
        self.kind == FileKind::Dir
    }
}

/// Sort key for the file list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortBy {
    /// By name (case-insensitive).
    Name,
    /// By size, largest last in ascending order.
    Size,
    /// By modification time.
    Modified,
    /// By kind — directories always first.
    Kind,
}

impl SortBy {
    /// Next sort key in the cycle: Name → Size → Modified → Kind → Name.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Name => Self::Size,
            Self::Size => Self::Modified,
            Self::Modified => Self::Kind,
            Self::Kind => Self::Name,
        }
    }
}

/// Sort direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    /// Ascending.
    Asc,
    /// Descending.
    Desc,
}

impl SortOrder {
    /// Flip the direction.
    #[must_use]
    pub const fn flipped(self) -> Self {
        match self {
            Self::Asc => Self::Desc,
            Self::Desc => Self::Asc,
        }
    }
}

/// Full sort specification (key + direction).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortSpec {
    /// Sort key.
    pub by: SortBy,
    /// Sort direction.
    pub order: SortOrder,
}

impl Default for SortSpec {
    fn default() -> Self {
        Self {
            by: SortBy::Name,
            order: SortOrder::Asc,
        }
    }
}

/// Internal clipboard payload for yank/cut/paste.
#[derive(Debug, Clone, Default)]
pub struct Clipboard {
    /// Absolute paths held by the clipboard.
    pub paths: Vec<PathBuf>,
    /// `true` when entries were cut — paste moves instead of copies.
    pub cut: bool,
}

/// One content-search hit: file, 1-based line, matched text.
#[derive(Debug, Clone)]
pub struct SearchHit {
    /// Absolute path of the file.
    pub path: PathBuf,
    /// 1-based line number.
    pub line: u32,
    /// Matched line text (trimmed).
    pub text: String,
}
