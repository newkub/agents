//! [`GitOps`] adapter — delegates to `wrikka-git` (shared CLI wrapper).

use std::path::{Path, PathBuf};

use crate::application::ports::GitOps;
use crate::domain::git::GitReport;
use crate::shared::kernel::{Error, Result};

/// Git operations via `wrikka-git`.
#[derive(Debug, Default, Clone, Copy)]
pub struct GitAdapter;

impl GitAdapter {
    /// Create the adapter.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

fn map<T>(r: wrikka_git::Result<T>) -> Result<T> {
    r.map_err(|e| Error::System(e.to_string()))
}

impl GitOps for GitAdapter {
    fn repo_root(&self, dir: &Path) -> Option<PathBuf> {
        wrikka_git::Git::new().repo_root(dir)
    }

    fn status(&self, dir: &Path) -> Result<GitReport> {
        map(wrikka_git::Git::new().status(dir))
    }

    fn set_staged(&self, dir: &Path, path: &str, staged: bool) -> Result<()> {
        map(wrikka_git::Git::new().set_staged(dir, path, staged))
    }

    fn tags(&self, dir: &Path) -> Result<Vec<String>> {
        let out = map(wrikka_git::Git::new().run(dir, &["tag", "-l"]))?;
        Ok(out.lines().map(str::to_string).collect())
    }

    fn tag_create(&self, dir: &Path, name: &str) -> Result<()> {
        map(wrikka_git::Git::new().run(dir, &["tag", name])).map(|_| ())
    }

    fn rebase(&self, dir: &Path, target: &str) -> Result<()> {
        map(wrikka_git::Git::new().run(dir, &["rebase", target])).map(|_| ())
    }

    fn cherry_pick(&self, dir: &Path, rev: &str) -> Result<()> {
        map(wrikka_git::Git::new().run(dir, &["cherry-pick", rev])).map(|_| ())
    }

    fn revert(&self, dir: &Path, rev: &str) -> Result<()> {
        map(wrikka_git::Git::new().run(dir, &["revert", "--no-edit", rev])).map(|_| ())
    }

    fn commit_amend(&self, dir: &Path) -> Result<()> {
        map(wrikka_git::Git::new().run(dir, &["commit", "--amend", "--no-edit"])).map(|_| ())
    }

    fn stage_all(&self, dir: &Path) -> Result<()> {
        map(wrikka_git::Git::new().run(dir, &["add", "-A"])).map(|_| ())
    }

    fn commit(&self, dir: &Path, message: &str) -> Result<()> {
        map(wrikka_git::Git::new().commit(dir, message))
    }

    fn fetch(&self, dir: &Path) -> Result<()> {
        map(wrikka_git::Git::new().fetch(dir))
    }

    fn pull(&self, dir: &Path) -> Result<()> {
        map(wrikka_git::Git::new().pull(dir))
    }

    fn push(&self, dir: &Path) -> Result<()> {
        map(wrikka_git::Git::new().push(dir))
    }

    fn branches(&self, dir: &Path) -> Result<Vec<(String, bool)>> {
        map(wrikka_git::Git::new().branches(dir))
    }

    fn checkout(&self, dir: &Path, name: &str) -> Result<()> {
        map(wrikka_git::Git::new().checkout(dir, name))
    }

    fn create_branch(&self, dir: &Path, name: &str) -> Result<()> {
        map(wrikka_git::Git::new().create_branch(dir, name))
    }

    fn log(&self, dir: &Path, count: usize) -> Result<Vec<String>> {
        map(wrikka_git::Git::new().log(dir, count))
    }

    fn contributors(&self, dir: &Path, path: &str, count: usize) -> Result<Vec<String>> {
        map(wrikka_git::Git::new().contributors(dir, path, count))
    }

    fn blame(&self, dir: &Path, path: &str) -> Result<Vec<String>> {
        map(wrikka_git::Git::new().blame(dir, path))
    }

    fn file_history(&self, dir: &Path, path: &str, count: usize) -> Result<Vec<String>> {
        map(wrikka_git::Git::new().file_history(dir, path, count))
    }

    fn diff(&self, dir: &Path, path: Option<&str>) -> Result<String> {
        map(wrikka_git::Git::new().diff(dir, path))
    }

    fn restore(&self, dir: &Path, path: &str) -> Result<()> {
        map(wrikka_git::Git::new().restore(dir, path))
    }

    fn stash_list(&self, dir: &Path) -> Result<Vec<String>> {
        map(wrikka_git::Git::new().stash_list(dir))
    }

    fn stash_push(&self, dir: &Path, msg: &str) -> Result<()> {
        map(wrikka_git::Git::new().stash_push(dir, msg))
    }

    fn stash_pop(&self, dir: &Path) -> Result<()> {
        map(wrikka_git::Git::new().stash_pop(dir))
    }

    fn stash_drop(&self, dir: &Path) -> Result<()> {
        map(wrikka_git::Git::new().stash_drop(dir))
    }
}
