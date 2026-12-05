//! Agent sessions — ZeroClaw-backed chat sessions for cli-agents.
//!
//! Sessions persist to `<data-dir>/agents.db` `agents` table as JSON
//! blobs (legacy `<data-dir>/agents.json` kept as fallback/import
//! source). Each message runs `zeroclaw agent -a <alias> -m <msg>`
//! (one-shot; the runtime keeps provider/session state itself) or the
//! ZeroClaw ACP protocol (`zeroclaw acp`, streamed deltas) when
//! available. Custom command via `cli-agents.toml` `[agents]
//! cmd = "... {alias} ... {msg} ..."` (legacy `.tui.toml` still read).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub use crate::domain::agents::{AgentSession, ChatMsg};
pub use super::agent_run::AgentEvent;

use super::agent_store::agent_rows;
use super::sqlite::SqliteDb;

/// Sessions store + agent command runner + optional ACP pool.
#[derive(Default)]
pub struct AgentManager {
    pub(crate) sessions: Vec<AgentSession>,
    pub(crate) sel: usize,
    /// Command template — `{alias}`/`{msg}`/`{model}` placeholders.
    cmd: String,
    /// `{model}` substitution value (empty = none).
    model: String,
    /// State dir (`<data-dir>`) — sqlite db, agents.json, acp ids.
    pub(crate) state_dir: PathBuf,
    store: PathBuf,
    db: Option<SqliteDb>,
    /// Transient status line for the UI.
    pub status: String,
    /// A streaming agent reply is open (deltas not yet persisted).
    pub(crate) stream_open: bool,
    /// A prompt is in flight (set by `send_async`, cleared on reply).
    pub(crate) busy: bool,
    /// ZeroClaw ACP client pool (lazy — spawned on first send).
    pub(crate) acp: Option<Arc<Mutex<super::agent_run::AcpPool>>>,
    /// ACP spawn/connect already failed — stay on one-shot fallback.
    pub(crate) acp_dead: bool,
    /// `agents.acp` setting — `false` forces the one-shot runner.
    pub(crate) acp_enabled: bool,
}

impl AgentManager {
    /// Load sessions from `<state>/agents.db` (legacy `agents.json`
    /// imported when the table is empty; JSON fallback if sqlite fails).
    /// `state` is the cli-agents data dir; `work` is the working dir used
    /// for the default session, command-template lookup and templates.
    #[must_use]
    pub fn load(state: &Path, work: &Path) -> Self {
        let store = state.join("agents.json");
        let db = SqliteDb::open(state);
        let mut mgr = Self {
            store,
            db,
            state_dir: state.to_path_buf(),
            cmd: crate::adapters::agent_cmd::agent_cmd(work),
            acp_enabled: true,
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
                dir: work.to_path_buf(),
                work_dir: PathBuf::new(),
                log: vec![],
            });
        }
        mgr
    }

    /// Current command template (`{alias}`/`{msg}`/`{model}`).
    #[must_use]
    pub fn cmd_template(&self) -> String {
        self.cmd.clone()
    }

    /// Command template with `{model}` substituted.
    #[must_use]
    pub fn cmd_resolved(&self) -> String {
        if self.model.is_empty() {
            self.cmd.clone()
        } else {
            self.cmd.replace("{model}", &self.model)
        }
    }

    /// Override the agent command template.
    pub fn set_cmd(&mut self, cmd: &str) {
        self.cmd = cmd.to_string();
    }

    /// Set the `{model}` substitution (`""` clears it).
    pub fn set_model(&mut self, model: &str) {
        self.model = model.to_string();
    }

    /// Enable/disable the ZeroClaw ACP path (`agents.acp` setting).
    pub fn set_acp_enabled(&mut self, on: bool) {
        self.acp_enabled = on;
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

    /// Select session `idx` (clamped).
    pub fn select(&mut self, idx: usize) {
        if !self.sessions.is_empty() {
            self.sel = idx.min(self.sessions.len() - 1);
        }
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

    /// Index of the most recently active session (last message `at`).
    #[must_use]
    pub fn most_recent(&self) -> usize {
        self.sessions
            .iter()
            .enumerate()
            .max_by_key(|(_, s)| s.last_at())
            .map(|(i, _)| i)
            .unwrap_or(0)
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
            work_dir: PathBuf::new(),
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

    /// Set the active session's working-dir override (`--cwd`).
    /// An empty path clears the override.
    pub fn set_work_dir(&mut self, dir: &Path) {
        if let Some(sess) = self.sessions.get_mut(self.sel) {
            sess.work_dir = dir.to_path_buf();
            self.save();
        }
    }

    /// Insert or replace a session by name (import/restore).
    /// Existing sessions keep their position; new ones are appended.
    pub fn upsert_session(&mut self, sess: AgentSession) {
        match self
            .sessions
            .iter()
            .position(|s| s.name == sess.name)
        {
            Some(i) => self.sessions[i] = sess,
            None => self.sessions.push(sess),
        }
        self.save();
    }

    /// Whether a prompt is currently streaming.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.busy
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

impl crate::application::ports::AgentOps for AgentManager {
    fn len(&self) -> usize {
        AgentManager::len(self)
    }
    fn sessions(&self) -> &[AgentSession] {
        AgentManager::sessions(self)
    }
    fn sel(&self) -> usize {
        AgentManager::sel(self)
    }
    fn select(&mut self, idx: usize) {
        AgentManager::select(self, idx)
    }
    fn move_sel(&mut self, delta: isize) {
        AgentManager::move_sel(self, delta)
    }
    fn most_recent(&self) -> usize {
        AgentManager::most_recent(self)
    }
    fn create(&mut self, name: &str, dir: &Path) {
        AgentManager::create(self, name, dir)
    }
    fn rename_sel(&mut self, name: &str) {
        AgentManager::rename_sel(self, name)
    }
    fn delete_sel(&mut self) {
        AgentManager::delete_sel(self)
    }
    fn clear_log(&mut self) {
        AgentManager::clear_log(self)
    }
    fn send_async(
        &mut self,
        msg: &str,
    ) -> crate::shared::kernel::Result<
        std::sync::mpsc::Receiver<AgentEvent>,
    > {
        AgentManager::send_async(self, msg)
    }
    fn cancel(&mut self) {
        AgentManager::cancel(self)
    }
    fn finish_reply(&mut self, text: String) {
        AgentManager::finish_reply(self, text)
    }
    fn push_delta(&mut self, delta: &str) {
        AgentManager::push_delta(self, delta)
    }
    fn push_tool(&mut self, line: &str) {
        AgentManager::push_tool(self, line)
    }
    fn busy(&self) -> bool {
        AgentManager::busy(self)
    }
    fn status(&self) -> &str {
        self.status.as_str()
    }
    fn set_status(&mut self, status: &str) {
        self.status = status.to_string();
    }
    fn cmd_template(&self) -> String {
        AgentManager::cmd_template(self)
    }
    fn set_cmd(&mut self, cmd: &str) {
        AgentManager::set_cmd(self, cmd)
    }
    fn set_model(&mut self, model: &str) {
        AgentManager::set_model(self, model)
    }
    fn set_acp_enabled(&mut self, on: bool) {
        AgentManager::set_acp_enabled(self, on)
    }
    fn set_work_dir(&mut self, dir: &Path) {
        AgentManager::set_work_dir(self, dir)
    }
    fn upsert_session(&mut self, sess: AgentSession) {
        AgentManager::upsert_session(self, sess)
    }
}
