//! [`SystemOps`] adapter — open files with the OS handler, system clipboard.

use std::path::Path;

use crate::application::ports::SystemOps;
use crate::shared::kernel::Result;

/// OS integration via the `open` and `arboard` crates.
#[derive(Default)]
pub struct SystemAdapter {
    clipboard: std::sync::Mutex<Option<arboard::Clipboard>>,
}

impl SystemAdapter {
    /// Create the adapter. The clipboard is created lazily on first use.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl SystemOps for SystemAdapter {
    fn open_path(&self, path: &Path) -> Result<()> {
        open::that(path).map_err(|e| crate::shared::kernel::Error::System(e.to_string()))
    }

    fn copy_text(&self, text: &str) -> Result<()> {
        let mut guard = self.clipboard.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(arboard::Clipboard::new()?);
        }
        if let Some(cb) = guard.as_mut() {
            cb.set_text(text)?;
        }
        drop(guard);
        Ok(())
    }

    fn content_search(
        &self,
        query: &str,
        cwd: &Path,
        limit: usize,
    ) -> Result<Vec<crate::domain::models::SearchHit>> {
        self.rg_search(query, cwd, limit)
    }
}

impl SystemAdapter {
    /// `rg` content search — `path:line:text` rows, cwd-relative paths.
    fn rg_search(
        &self,
        query: &str,
        cwd: &Path,
        limit: usize,
    ) -> Result<Vec<crate::domain::models::SearchHit>> {
        let out = std::process::Command::new("rg")
            .args([
                "--line-number",
                "--no-heading",
                "--color=never",
                "--max-count",
                "200",
                "--",
                query,
            ])
            .current_dir(cwd)
            .output()
            .map_err(|e| crate::shared::kernel::Error::System(format!("rg: {e}")))?;
        // rg exits 1 on no matches — not an error.
        let mut hits = Vec::new();
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let mut parts = line.splitn(3, ':');
            let (Some(rel), Some(num), Some(text)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let Ok(line_no) = num.trim().parse::<u32>() else {
                continue;
            };
            hits.push(crate::domain::models::SearchHit {
                path: cwd.join(rel),
                line: line_no,
                text: text.trim().chars().take(120).collect(),
            });
            if hits.len() >= limit {
                break;
            }
        }
        Ok(hits)
    }
}
