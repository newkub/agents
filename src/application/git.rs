//! Git use case — thin wrapper over the [`GitOps`] port for the Git tab.

use std::path::Path;

use crate::application::ports::GitOps;
use crate::domain::git::GitReport;
use crate::shared::kernel::Result;

/// Drives git status/stage/commit/push for the current directory.
pub struct GitUseCase<G: GitOps> {
    adapter: G,
}

impl<G: GitOps> GitUseCase<G> {
    /// Create the use case.
    pub fn new(adapter: G) -> Self {
        Self { adapter }
    }

    /// Repo root containing `dir`, if inside a repository.
    #[must_use]
    pub fn repo_root(&self, dir: &Path) -> Option<std::path::PathBuf> {
        self.adapter.repo_root(dir)
    }

    /// Status snapshot for `dir`.
    pub fn status(&self, dir: &Path) -> Result<GitReport> {
        self.adapter.status(dir)
    }

    /// Stage or unstage `path`.
    pub fn set_staged(&self, dir: &Path, path: &str, staged: bool) -> Result<()> {
        self.adapter.set_staged(dir, path, staged)
    }

    /// Commit with `message`.
    pub fn commit(&self, dir: &Path, message: &str) -> Result<()> {
        self.adapter.commit(dir, message)
    }

    /// Fetch all remotes.
    pub fn fetch(&self, dir: &Path) -> Result<()> {
        self.adapter.fetch(dir)
    }

    /// Pull with fast-forward only.
    pub fn pull(&self, dir: &Path) -> Result<()> {
        self.adapter.pull(dir)
    }

    /// List tags.
    pub fn tags(&self, dir: &Path) -> Result<Vec<String>> {
        self.adapter.tags(dir)
    }

    /// Create a tag at HEAD.
    pub fn tag_create(&self, dir: &Path, name: &str) -> Result<()> {
        self.adapter.tag_create(dir, name)
    }

    /// Rebase onto target.
    pub fn rebase(&self, dir: &Path, target: &str) -> Result<()> {
        self.adapter.rebase(dir, target)
    }

    /// Cherry-pick a commit.
    pub fn cherry_pick(&self, dir: &Path, rev: &str) -> Result<()> {
        self.adapter.cherry_pick(dir, rev)
    }

    /// Revert a commit.
    pub fn revert(&self, dir: &Path, rev: &str) -> Result<()> {
        self.adapter.revert(dir, rev)
    }

    /// Amend the last commit (keep message).
    pub fn commit_amend(&self, dir: &Path) -> Result<()> {
        self.adapter.commit_amend(dir)
    }

    /// Stage all changes.
    pub fn stage_all(&self, dir: &Path) -> Result<()> {
        self.adapter.stage_all(dir)
    }

    /// Push current branch.
    pub fn push(&self, dir: &Path) -> Result<()> {
        self.adapter.push(dir)
    }

    /// Local branches as `(name, is_head)`.
    pub fn branches(&self, dir: &Path) -> Result<Vec<(String, bool)>> {
        self.adapter.branches(dir)
    }

    /// Switch to branch `name`.
    pub fn checkout(&self, dir: &Path, name: &str) -> Result<()> {
        self.adapter.checkout(dir, name)
    }

    /// Create and switch to a new branch.
    pub fn create_branch(&self, dir: &Path, name: &str) -> Result<()> {
        self.adapter.create_branch(dir, name)
    }

    /// Recent commits as display lines.
    pub fn log(&self, dir: &Path, count: usize) -> Result<Vec<String>> {
        self.adapter.log(dir, count)
    }

    /// `git diff` output — `path` scopes to one file.
    pub fn diff(&self, dir: &Path, path: Option<&str>) -> Result<String> {
        self.adapter.diff(dir, path)
    }

    /// Top contributors for `path`.
    pub fn contributors(&self, dir: &Path, path: &str, count: usize) -> Result<Vec<String>> {
        self.adapter.contributors(dir, path, count)
    }

    /// Per-line blame (`author │ content`, first ~300 lines).
    pub fn blame(&self, dir: &Path, path: &str) -> Result<Vec<String>> {
        self.adapter.blame(dir, path)
    }

    /// Last commits touching `path`.
    pub fn file_history(&self, dir: &Path, path: &str, count: usize) -> Result<Vec<String>> {
        self.adapter.file_history(dir, path, count)
    }

    /// Discard worktree changes for `path`.
    pub fn restore(&self, dir: &Path, path: &str) -> Result<()> {
        self.adapter.restore(dir, path)
    }

    /// Stash list entries.
    pub fn stash_list(&self, dir: &Path) -> Result<Vec<String>> {
        self.adapter.stash_list(dir)
    }

    /// `git stash push -m msg`.
    pub fn stash_push(&self, dir: &Path, msg: &str) -> Result<()> {
        self.adapter.stash_push(dir, msg)
    }

    /// `git stash pop`.
    pub fn stash_pop(&self, dir: &Path) -> Result<()> {
        self.adapter.stash_pop(dir)
    }

    /// `git stash drop` latest stash.
    pub fn stash_drop(&self, dir: &Path) -> Result<()> {
        self.adapter.stash_drop(dir)
    }
}
