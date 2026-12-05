//! Data-dir resolution — single source for where cli-agents stores state.
//!
//! Priority: explicit `--data-dir` > `CLI_AGENTS_HOME` env >
//! `~/cli-agents`. Sessions/settings live in `<data-dir>/agents.db`
//! (JSON fallbacks: `agents.json`, `settings.json`), ACP session ids in
//! `<data-dir>/acp_sessions.json`, exported chats in
//! `<data-dir>/chats/`.

use std::path::{Path, PathBuf};

/// Resolve the data dir. `flag` is the `--data-dir` CLI value (if any).
#[must_use]
pub fn data_dir(flag: Option<&Path>) -> PathBuf {
    if let Some(d) = flag {
        if !d.as_os_str().is_empty() {
            return d.to_path_buf();
        }
    }
    if let Ok(d) = std::env::var("CLI_AGENTS_HOME") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    home_dir().join("cli-agents")
}

/// `$HOME` on unix, `%USERPROFILE%` on Windows, `.` as last resort.
#[must_use]
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `<data>/acp_sessions.json` — persisted ZeroClaw ACP session ids.
#[must_use]
pub fn acp_sessions_path(data: &Path) -> PathBuf {
    data.join("acp_sessions.json")
}

/// `<data>/chats` — `/export` output directory.
#[must_use]
pub fn chats_dir(data: &Path) -> PathBuf {
    data.join("chats")
}

/// `<data>/exports` — `session export` JSON output directory.
#[must_use]
pub fn exports_dir(data: &Path) -> PathBuf {
    data.join("exports")
}
