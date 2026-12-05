//! Agent domain models — pure data, serde-serializable, no I/O.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// One chat message in a session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMsg {
    /// `user`, `agent` or `tool`.
    pub role: String,
    /// Message text.
    pub text: String,
    /// Unix-ish timestamp seconds.
    pub at: u64,
}

/// One agent session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSession {
    /// Display name / zeroclaw alias.
    pub name: String,
    /// Session base dir (where the session was created).
    pub dir: PathBuf,
    /// Optional working-dir override (`--cwd`) — the agent runs here
    /// while the session record stays in the data dir. Empty = `dir`.
    #[serde(default)]
    pub work_dir: PathBuf,
    /// Chat log.
    pub log: Vec<ChatMsg>,
}

impl AgentSession {
    /// Effective working dir for prompts/runs — `work_dir` when set,
    /// else the session `dir`.
    #[must_use]
    pub fn work_dir(&self) -> &Path {
        if self.work_dir.as_os_str().is_empty() {
            &self.dir
        } else {
            &self.work_dir
        }
    }

    /// Timestamp of the most recent message, if any.
    #[must_use]
    pub fn last_at(&self) -> u64 {
        self.log.last().map(|m| m.at).unwrap_or(0)
    }
}

/// Aggregate usage stats for one session (`stats` command). The ACP
/// backend does not report token usage, so `tokens` stays `None` —
/// callers must label it honestly rather than fake a number.
#[derive(Debug, Clone, Serialize)]
pub struct SessionStats {
    /// Session name.
    pub name: String,
    /// Session base dir.
    pub dir: PathBuf,
    /// Effective working dir.
    pub work_dir: PathBuf,
    /// Total messages in the log.
    pub messages: usize,
    /// `user` messages.
    pub user: usize,
    /// `agent` messages.
    pub agent: usize,
    /// `tool` messages.
    pub tool: usize,
    /// Total message characters (proxy for volume, not tokens).
    pub chars: usize,
    /// Token count — `None` because the backend doesn't report usage.
    pub tokens: Option<u64>,
    /// Timestamp of the last message, if any.
    pub last_at: u64,
}
