//! Agents use case — wraps the `AgentOps` port (session store +
//! streaming prompt runner) behind a small facade shared by the CLI
//! and the TUI.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use super::paths;
use super::ports::{AgentEvent, AgentOps, ApprovalPrompt};
use crate::domain::agents::AgentSession;
use crate::shared::kernel::Result;

/// Agents facade — sessions, chat log, streaming sends, approvals.
pub struct AgentsUseCase<A: AgentOps> {
    adapter: A,
}

impl<A: AgentOps> AgentsUseCase<A> {
    /// Wrap an adapter.
    pub fn new(adapter: A) -> Self {
        Self { adapter }
    }

    /// All sessions.
    #[must_use]
    pub fn sessions(&self) -> &[AgentSession] {
        self.adapter.sessions()
    }

    /// Number of sessions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.adapter.len()
    }

    /// Selected index.
    #[must_use]
    pub fn sel(&self) -> usize {
        self.adapter.sel()
    }

    /// Active session.
    #[must_use]
    pub fn active(&self) -> Option<&AgentSession> {
        self.adapter.active()
    }

    /// Select session `idx`.
    pub fn select(&mut self, idx: usize) {
        self.adapter.select(idx);
    }

    /// Select the most recently active session (`--continue`).
    pub fn select_last(&mut self) {
        let i = self.adapter.most_recent();
        self.adapter.select(i);
    }

    /// Cycle selection by `delta` (wraps).
    pub fn move_sel(&mut self, delta: isize) {
        self.adapter.move_sel(delta);
    }

    /// Create a session named `name` working in `dir`.
    pub fn create(&mut self, name: &str, dir: &Path) {
        self.adapter.create(name, dir);
    }

    /// Rename the active session.
    pub fn rename(&mut self, name: &str) {
        self.adapter.rename_sel(name);
    }

    /// Delete the active session.
    pub fn delete_active(&mut self) {
        self.adapter.delete_sel();
    }

    /// Clear the active session's chat log.
    pub fn clear_log(&mut self) {
        self.adapter.clear_log();
    }

    /// Send `msg` — returns the stream receiver. Fold events with
    /// [`Self::apply_event`]; permission prompts come back from it and
    /// must be answered via `prompt.respond`.
    pub fn send(&mut self, msg: &str) -> Result<Receiver<AgentEvent>> {
        self.adapter.send_async(msg)
    }

    /// Fold one stream event into the session log. Returns the
    /// permission prompt when the event is an `Approval`.
    pub fn apply_event(&mut self, ev: AgentEvent) -> Option<ApprovalPrompt> {
        match ev {
            AgentEvent::Delta(d) => self.adapter.push_delta(&d),
            AgentEvent::Tool(t) => self.adapter.push_tool(&t),
            AgentEvent::Done(t) => {
                self.adapter.set_status("replied");
                self.adapter.finish_reply(t);
            }
            AgentEvent::Approval(p) => return Some(p),
        }
        None
    }

    /// Append a local note/tool line to the active session log
    /// (rendered muted — used for `/help`, `/sessions`, export status).
    pub fn push_note(&mut self, text: &str) {
        self.adapter.push_tool(text);
    }

    /// Cancel the in-flight run.
    pub fn cancel(&mut self) {
        self.adapter.cancel();
    }

    /// Whether a prompt is streaming.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.adapter.busy()
    }

    /// Status line.
    #[must_use]
    pub fn status(&self) -> &str {
        self.adapter.status()
    }

    /// Set the status line.
    pub fn set_status(&mut self, status: &str) {
        self.adapter.set_status(status);
    }

    /// Command template (`{alias}`/`{msg}`/`{model}`).
    #[must_use]
    pub fn cmd_template(&self) -> String {
        self.adapter.cmd_template()
    }

    /// Set the command template.
    pub fn set_cmd(&mut self, cmd: &str) {
        self.adapter.set_cmd(cmd);
    }

    /// Set the `{model}` substitution (`""` clears).
    pub fn set_model(&mut self, model: &str) {
        self.adapter.set_model(model);
    }

    /// Enable/disable the ACP protocol path.
    pub fn set_acp(&mut self, on: bool) {
        self.adapter.set_acp_enabled(on);
    }

    /// `[agents.templates]` prompts resolved from `work` ancestors.
    #[must_use]
    pub fn templates(&self, work: &Path) -> Vec<(String, String)> {
        crate::adapters::agent_cmd::agent_templates(work)
    }

    /// Export the active session log to `<data>/chats/<name>.md`.
    pub fn export_active(&self, data_dir: &Path) -> Result<PathBuf> {
        let sess = self
            .active()
            .ok_or_else(|| crate::shared::kernel::Error::System("no session".into()))?;
        Ok(export_session(sess, &paths::chats_dir(data_dir)))
    }
}

/// Write `sess`'s log as markdown into `dir` (`<name>.md`).
pub fn export_session(sess: &AgentSession, dir: &Path) -> PathBuf {
    let _ = std::fs::create_dir_all(dir);
    let safe: String = sess
        .name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path = dir.join(format!("{safe}.md"));
    let mut md = format!("# {}\n\n", sess.name);
    for m in &sess.log {
        md.push_str(&format!("**{}** · {}\n\n{}\n\n", m.role, m.at, m.text));
    }
    let _ = std::fs::write(&path, md);
    path
}
