//! Agent sessions — ZeroClaw-backed chat sessions for the Agents tab.
//!
//! Sessions persist to the `.tui/tui.db` `agents` table as JSON blobs
//! (legacy `.tui/agents.json` kept as fallback/import source).
//! Each message runs `zeroclaw agent -a <alias> -m <msg>` (one-shot; the
//! runtime keeps provider/session state itself). Custom command via
//! `.tui.toml` `[agents] cmd = "... {alias} ... {msg} ..."`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::agent_store::agent_rows;
use super::sqlite::SqliteDb;
/// One chat message in a session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMsg {
    /// `user` or `agent`.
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

/// Sessions store + agent command runner.
#[derive(Debug, Default)]
pub struct AgentManager {
    pub(crate) sessions: Vec<AgentSession>,
    pub(crate) sel: usize,
    /// Command template — `{alias}`/`{msg}` placeholders.
    cmd: String,
    store: PathBuf,
    db: Option<SqliteDb>,
    /// Transient status line for the info pane.
    pub status: String,
    /// A streaming agent reply is open (deltas not yet persisted).
    pub(crate) stream_open: bool,
}

impl AgentManager {
    /// Load sessions from `<root>/.tui/tui.db` (legacy `agents.json`
    /// imported when the table is empty; JSON fallback if sqlite fails).
    #[must_use]
    pub fn load(root: &Path) -> Self {
        let dir = crate::application::paths::tui_dir(root);
        let store = dir.join("agents.json");
        let db = SqliteDb::open(&dir);
        let mut mgr = Self {
            store,
            db,
            cmd: crate::adapters::agent_cmd::agent_cmd(root),
            ..Self::default()
        };
        let rows = mgr
            .db
            .as_ref()
            .and_then(|d| d.agents_all().ok())
            .unwrap_or_default();
        if !rows.is_empty() {
            mgr.sessions = rows
                .iter()
                .filter_map(|r| serde_json::from_str::<AgentSession>(&r.data).ok())
                .collect();
        } else {
            // Fallback + one-time migration from legacy JSON.
            if let Ok(text) = std::fs::read_to_string(&mgr.store) {
                if let Ok(list) = serde_json::from_str::<Vec<AgentSession>>(&text) {
                    mgr.sessions = list;
                }
            }
            if let Some(d) = &mgr.db {
                if !mgr.sessions.is_empty() {
                    let _ = d.agents_replace_all(&agent_rows(&mgr.sessions));
                }
            }
        }
        if mgr.sessions.is_empty() {
            mgr.sessions.push(AgentSession {
                name: "default".into(),
                dir: root.to_path_buf(),
                log: vec![],
            });
        }
        mgr
    }

    /// Current command template (`{alias}`/`{msg}`).
    #[must_use]
    pub fn cmd_template(&self) -> String {
        self.cmd.clone()
    }

    /// Override the agent command template (`{alias}`/`{msg}`).
    pub fn set_cmd(&mut self, cmd: &str) {
        self.cmd = cmd.to_string();
    }

    /// Number of sessions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.sessions.len()
    }

    /// Whether there are no sessions.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    /// Selected session index.
    #[must_use]
    pub fn sel(&self) -> usize {
        self.sel
    }

    /// All sessions.
    #[must_use]
    pub fn sessions(&self) -> &[AgentSession] {
        &self.sessions
    }

    /// Active session, if any.
    #[must_use]
    pub fn active(&self) -> Option<&AgentSession> {
        self.sessions.get(self.sel)
    }

    /// Move selection.
    pub fn move_sel(&mut self, delta: isize) {
        let n = self.sessions.len();
        if n == 0 {
            return;
        }
        self.sel = (self.sel as isize + delta).rem_euclid(n as isize) as usize;
    }

    /// Create a session with `name` in `dir`.
    pub fn create(&mut self, name: &str, dir: &Path) {
        self.sessions.push(AgentSession {
            name: name.to_string(),
            dir: dir.to_path_buf(),
            log: vec![],
        });
        self.sel = self.sessions.len() - 1;
        self.save();
    }

    /// Rename the selected session.
    pub fn rename_sel(&mut self, name: &str) {
        if let Some(sess) = self.sessions.get_mut(self.sel) {
            sess.name = name.to_string();
            self.save();
        }
    }

    /// Delete the selected session.
    pub fn delete_sel(&mut self) {
        if self.sessions.is_empty() {
            return;
        }
        self.sessions.remove(self.sel);
        self.sel = self.sel.min(self.sessions.len().saturating_sub(1));
        self.save();
    }

    pub(crate) fn save(&self) {
        if let Some(db) = &self.db {
            let _ = db.agents_replace_all(&agent_rows(&self.sessions));
            return;
        }
        if let Some(parent) = self.store.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.sessions) {
            let _ = std::fs::write(&self.store, json);
        }
    }
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
