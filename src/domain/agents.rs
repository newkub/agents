//! Agent domain models — pure data, serde-serializable, no I/O.

use std::path::PathBuf;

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
    /// Working dir for the agent.
    pub dir: PathBuf,
    /// Chat log.
    pub log: Vec<ChatMsg>,
}

impl AgentSession {
    /// Timestamp of the most recent message, if any.
    #[must_use]
    pub fn last_at(&self) -> u64 {
        self.log.last().map(|m| m.at).unwrap_or(0)
    }
}
