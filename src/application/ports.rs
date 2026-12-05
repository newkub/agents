//! Port traits — the boundary between application logic and adapters.

use std::path::Path;
use std::sync::mpsc::Receiver;

use crate::domain::agents::AgentSession;
use crate::shared::kernel::Result;

/// Agent backend port — session store + prompt runner.
pub trait AgentOps {
    /// Number of sessions.
    fn len(&self) -> usize;

    /// All sessions.
    fn sessions(&self) -> &[AgentSession];

    /// Selected session index.
    fn sel(&self) -> usize;

    /// Active session, if any.
    fn active(&self) -> Option<&AgentSession> {
        self.sessions().get(self.sel())
    }

    /// Select session `idx` (clamped).
    fn select(&mut self, idx: usize);

    /// Move selection by `delta` (wraps).
    fn move_sel(&mut self, delta: isize);

    /// Index of the most recently active session.
    fn most_recent(&self) -> usize;

    /// Create a session with `name` in `dir`.
    fn create(&mut self, name: &str, dir: &Path);

    /// Rename the selected session.
    fn rename_sel(&mut self, name: &str);

    /// Delete the selected session.
    fn delete_sel(&mut self);

    /// Clear the active session's chat log.
    fn clear_log(&mut self);

    /// Send `msg` on a background thread; events arrive on the
    /// returned receiver (`Delta`/`Tool`/`Done`/`Approval`).
    fn send_async(&mut self, msg: &str) -> Result<Receiver<AgentEvent>>;

    /// Cancel the in-flight run.
    fn cancel(&mut self);

    /// Append a finished reply and clear the busy flag.
    fn finish_reply(&mut self, text: String);

    /// Append a streaming text delta.
    fn push_delta(&mut self, delta: &str);

    /// Append a tool-call status line.
    fn push_tool(&mut self, line: &str);

    /// Whether a prompt is currently streaming.
    fn busy(&self) -> bool;

    /// Transient status line.
    fn status(&self) -> &str;

    /// Set the status line.
    fn set_status(&mut self, status: &str);

    /// Current command template.
    fn cmd_template(&self) -> String;

    /// Override the command template.
    fn set_cmd(&mut self, cmd: &str);

    /// Set the `{model}` substitution (`""` clears).
    fn set_model(&mut self, model: &str);

    /// Enable/disable the ACP protocol path.
    fn set_acp_enabled(&mut self, on: bool);

    /// Set the active session's working-dir override (`--cwd`).
    /// Empty path clears the override (falls back to `dir`).
    fn set_work_dir(&mut self, dir: &Path);

    /// Insert or replace a session by name (import/restore). Persists.
    fn upsert_session(&mut self, sess: AgentSession);
}

/// Re-exported stream event (defined in `adapters::agent_run`).
pub use crate::adapters::agent::AgentEvent;
/// Re-exported permission prompt (defined in `adapters::acp`).
pub use crate::adapters::acp::ApprovalPrompt;

/// Settings backend port.
pub trait SettingsOps {
    /// All `(key, label, current)` rows.
    fn rows(&self) -> Vec<(String, String, String)>;
    /// Current value.
    fn get(&self, key: &str, default: &str) -> String;
    /// Persist a value.
    fn set(&mut self, key: &str, value: &str);
}
