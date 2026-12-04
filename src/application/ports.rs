//! Port traits — the boundary between application logic and adapters.

use std::path::{Path, PathBuf};

use crate::domain::git::GitReport;
use crate::domain::models::FileEntry;
use crate::shared::kernel::Result;

/// Filesystem operations the explorer needs.
pub trait FileSystem: Send + Sync {
    /// List immediate children of `dir`, sorted by name.
    fn list_dir(&self, dir: &Path) -> Result<Vec<FileEntry>>;

    /// Create an empty file `dir/name`.
    fn create_file(&self, dir: &Path, name: &str) -> Result<()>;

    /// Create a directory `dir/name`.
    fn create_dir(&self, dir: &Path, name: &str) -> Result<()>;

    /// Rename/move `from` to `to` (same or different parent).
    fn rename(&self, from: &Path, to: &Path) -> Result<()>;

    /// Copy `from` into directory `to_dir`, keeping the name.
    fn copy_into(&self, from: &Path, to_dir: &Path) -> Result<()>;

    /// Move `from` into directory `to_dir`, keeping the name.
    fn move_into(&self, from: &Path, to_dir: &Path) -> Result<()>;

    /// Delete paths by moving them to the system trash.
    fn delete(&self, paths: &[PathBuf]) -> Result<()>;

    /// Whether `path` exists on disk.
    fn exists(&self, path: &Path) -> bool;
}

/// What the preview pane can show for one entry.
#[derive(Debug, Clone)]
pub enum Preview {
    /// A directory — child count + names for the icon-list preview.
    Dir {
        /// Number of immediate children.
        entries: usize,
        /// Child names (dirs first), capped by the adapter.
        children: Vec<String>,
    },
    /// Plain text content, already truncated by the adapter.
    Text {
        /// Preview lines.
        lines: Vec<String>,
        /// `true` when more content exists beyond the preview.
        truncated: bool,
        /// Suggested language for markdown-style rendering.
        is_markdown: bool,
    },
    /// An image — dimensions only (terminal rendering is out of scope).
    Image {
        /// Pixel width.
        width: u32,
        /// Pixel height.
        height: u32,
        /// File size in bytes.
        bytes: u64,
    },
    /// Binary or unreadable content.
    Binary {
        /// File size in bytes.
        bytes: u64,
    },
    /// Entry kind cannot be previewed.
    Unsupported,
}

/// Produces preview content for an entry.
pub trait Previewer: Send + Sync {
    /// Build a preview for `entry`.
    fn preview(&self, entry: &FileEntry) -> Result<Preview>;
}

/// OS integration: open files, system clipboard.
pub trait SystemOps: Send + Sync {
    /// Open `path` with the platform default handler.
    fn open_path(&self, path: &Path) -> Result<()>;

    /// Copy `text` to the system clipboard.
    fn copy_text(&self, text: &str) -> Result<()>;

    /// Content search under `cwd` via an external grep engine.
    /// Returns up to `limit` hits with absolute paths.
    fn content_search(
        &self,
        query: &str,
        cwd: &Path,
        limit: usize,
    ) -> Result<Vec<crate::domain::models::SearchHit>>;
}

/// Git repository operations for the Git tab.
pub trait GitOps: Send + Sync {
    /// Absolute root of the repo containing `dir`, if any.
    fn repo_root(&self, dir: &Path) -> Option<PathBuf>;

    /// Branch + status snapshot for the repo containing `dir`.
    fn status(&self, dir: &Path) -> Result<GitReport>;

    /// Stage (`staged = true`) or unstage `path` (repo-relative).
    fn set_staged(&self, dir: &Path, path: &str, staged: bool) -> Result<()>;

    /// List tags (`git tag -l`).
    fn tags(&self, dir: &Path) -> Result<Vec<String>>;
    /// Create an annotated-lightweight tag at HEAD.
    fn tag_create(&self, dir: &Path, name: &str) -> Result<()>;

    /// Rebase current branch onto `target` (`git rebase <target>`).
    fn rebase(&self, dir: &Path, target: &str) -> Result<()>;

    /// Cherry-pick a commit (`git cherry-pick <rev>`).
    fn cherry_pick(&self, dir: &Path, rev: &str) -> Result<()>;

    /// Revert a commit by its hash (`git revert --no-edit <rev>`).
    fn revert(&self, dir: &Path, rev: &str) -> Result<()>;

    /// Amend the last commit keeping its message.
    fn commit_amend(&self, dir: &Path) -> Result<()>;

    /// Stage every change (`git add -A`).
    fn stage_all(&self, dir: &Path) -> Result<()>;

    /// Commit staged changes with `message`.
    fn commit(&self, dir: &Path, message: &str) -> Result<()>;

    /// `git push` for the current branch.
    /// Fetch all remotes (`git fetch --all --prune`).
    fn fetch(&self, dir: &Path) -> Result<()>;

    /// Pull fast-forward only (`git pull --ff-only`).
    fn pull(&self, dir: &Path) -> Result<()>;

    fn push(&self, dir: &Path) -> Result<()>;

    /// Local branches as `(name, is_head)`.
    fn branches(&self, dir: &Path) -> Result<Vec<(String, bool)>>;

    /// Switch to branch `name`.
    fn checkout(&self, dir: &Path, name: &str) -> Result<()>;

    /// Create and switch to a new branch.
    fn create_branch(&self, dir: &Path, name: &str) -> Result<()>;

    /// Recent commits as display lines (`hash subject (age)`).
    fn log(&self, dir: &Path, count: usize) -> Result<Vec<String>>;

    /// `git diff` output — `path` scopes to one file, `None` = all.
    fn diff(&self, dir: &Path, path: Option<&str>) -> Result<String>;

    /// Top contributors for `path` (`count name` lines via shortlog).
    fn contributors(&self, dir: &Path, path: &str, count: usize) -> Result<Vec<String>>;

    /// Last commits touching `path` (`hash subject (age)` lines).
    fn file_history(&self, dir: &Path, path: &str, count: usize) -> Result<Vec<String>>;

    /// Per-line blame: `author │ content` for the first ~300 lines.
    fn blame(&self, dir: &Path, path: &str) -> Result<Vec<String>>;

    /// Discard worktree changes for `path` (`git restore`).
    fn restore(&self, dir: &Path, path: &str) -> Result<()>;

    /// Stash list entries.
    fn stash_list(&self, dir: &Path) -> Result<Vec<String>>;

    /// `git stash push -m msg`.
    fn stash_push(&self, dir: &Path, msg: &str) -> Result<()>;

    /// `git stash pop`.
    fn stash_pop(&self, dir: &Path) -> Result<()>;

    /// `git stash drop` latest stash.
    fn stash_drop(&self, dir: &Path) -> Result<()>;
}

/// GitHub backend port (gh CLI).
pub trait GithubOps {
    /// (authed, status_line, repo_name).
    fn probe(&mut self, dir: &Path);
    /// `true` when `gh auth` is valid.
    fn authed(&self) -> bool;
    /// Status line for the info strip.
    fn status(&self) -> &str;
    /// `owner/name` when a repo was detected.
    fn repo_name(&self) -> Option<String>;
    /// Rows for sub-tab `tab` (0=prs,1=issues,2=notifs,3=actions,4=releases,5=commits).
    fn rows(&self, tab: usize, dir: &Path) -> Vec<(u64, String, String, String)>;
    /// Open PR/issue `number` of `kind` ("pr"/"issue") in browser.
    fn open_web(&self, dir: &Path, kind: &str, number: u64) -> Result<()>;
}

/// Notes backend port.
pub trait NotesOps {
    /// `(name, path, size)` rows sorted by name.
    fn list(&self) -> Vec<(String, PathBuf, u64)>;
    /// Note content (lossy, capped).
    fn read(&self, path: &Path) -> String;
    /// Create `<name>.md`; returns path.
    fn create(&self, name: &str) -> PathBuf;
    /// Delete note file.
    fn delete(&self, path: &Path) -> std::io::Result<()>;
}

/// Tool list row tuple.
pub type ToolRow = (String, String, Vec<String>, String, String, String, String);

/// Dev-tools backend port.
pub trait ToolsOps {
    /// `(name, desc, commands, version, source, update)` rows.
    fn list(&self) -> Vec<ToolRow>;
    /// Status line.
    fn status(&self) -> &str;
    /// Probe `--version` for row `idx`.
    fn check_version(&mut self, idx: usize);
    /// Run update for row `idx`.
    fn update(&self, idx: usize) -> Result<String>;
    /// Run row `idx` first command detached.
    fn run(&self, idx: usize) -> Result<()>;
    /// Rescan all sources.
    fn rescan(&mut self, root: &Path);
}

/// Settings backend port.
pub trait SettingsOps {
    /// All `(key, label, current)` rows.
    fn rows(&self) -> Vec<(String, String, String)>;
    /// Current value.
    fn get(&self, key: &str, default: &str) -> String;
    /// Persist a value.
    fn set(&mut self, key: &str, value: &str);
}
