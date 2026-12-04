//! GitHub use case — wraps the `GithubOps` port.

use std::path::Path;

use super::ports::GithubOps;
use crate::shared::kernel::Result;

/// GitHub operations facade.
pub struct GithubUseCase<A: GithubOps> {
    adapter: A,
}

impl<A: GithubOps> GithubUseCase<A> {
    /// Wrap an adapter.
    pub fn new(adapter: A) -> Self {
        Self { adapter }
    }

    /// Probe gh/auth/repo for `dir`.
    pub fn probe(&mut self, dir: &Path) {
        self.adapter.probe(dir);
    }

    /// `true` when authenticated.
    pub fn authed(&self) -> bool {
        self.adapter.authed()
    }

    /// Status line.
    pub fn status(&self) -> &str {
        self.adapter.status()
    }

    /// Replace the adapter (background refresh result).
    pub fn replace(&mut self, adapter: A) {
        self.adapter = adapter;
    }

    /// `owner/name` when detected.
    pub fn repo_name(&self) -> Option<String> {
        self.adapter.repo_name()
    }

    /// Rows for sub-tab `tab`.
    pub fn rows(&self, tab: usize, dir: &Path) -> Vec<(u64, String, String, String)> {
        self.adapter.rows(tab, dir)
    }

    /// Open PR/issue in browser.
    pub fn open_web(&self, dir: &Path, kind: &str, number: u64) -> Result<()> {
        self.adapter.open_web(dir, kind, number)
    }
}
