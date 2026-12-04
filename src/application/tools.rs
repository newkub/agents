//! Tools use case — wraps the `ToolsOps` port.

use std::path::Path;

use super::ports::ToolsOps;
use crate::shared::kernel::Result;

/// Tool row as `(name, desc, commands, version, source, update)`.
pub type ToolRow = (String, String, Vec<String>, String, String, String, String);

/// Dev-tools operations facade.
pub struct ToolsUseCase<A: ToolsOps> {
    adapter: A,
}

impl<A: ToolsOps> ToolsUseCase<A> {
    /// Wrap an adapter.
    pub fn new(adapter: A) -> Self {
        Self { adapter }
    }

    /// All tool rows.
    pub fn list(&self) -> Vec<ToolRow> {
        self.adapter.list()
    }

    /// Status line.
    pub fn status(&self) -> &str {
        self.adapter.status()
    }

    /// Probe version for row `idx`.
    pub fn check_version(&mut self, idx: usize) {
        self.adapter.check_version(idx);
    }

    /// Run update for row `idx`.
    pub fn update(&self, idx: usize) -> Result<String> {
        self.adapter.update(idx)
    }

    /// Run row `idx` detached.
    pub fn run(&self, idx: usize) -> Result<()> {
        self.adapter.run(idx)
    }

    /// Rescan all sources.
    pub fn rescan(&mut self, root: &Path) {
        self.adapter.rescan(root);
    }

    /// Replace the adapter wholesale (background scan result).
    pub fn replace(&mut self, adapter: A) {
        self.adapter = adapter;
    }
}
