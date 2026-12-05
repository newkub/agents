//! Agents use case — wraps the `AgentOps` port (session store +
//! streaming prompt runner) behind a small facade shared by the CLI
//! and the TUI.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use super::paths;
use super::ports::{AgentEvent, AgentOps, ApprovalPrompt};
use crate::domain::agents::{AgentSession, SessionStats};
use crate::shared::kernel::{Error, Result};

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

    /// Find a session index by exact then case-insensitive name.
    /// Single source for name lookup — used by CLI and TUI.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<usize> {
        let want = name.trim();
        self.sessions()
            .iter()
            .position(|s| s.name == want)
            .or_else(|| {
                let w = want.to_lowercase();
                self.sessions()
                    .iter()
                    .position(|s| s.name.to_lowercase() == w)
            })
    }

    /// Create a session named `name` in `dir` — validates the name and
    /// rejects duplicates. Returns the new session index.
    pub fn create_session(&mut self, name: &str, dir: &Path) -> Result<usize> {
        let name = crate::application::validate::name(name).map_err(Error::System)?;
        if self.find(&name).is_some() {
            return Err(Error::System(format!("session already exists: {name}")));
        }
        self.adapter.create(&name, dir);
        Ok(self.adapter.len().saturating_sub(1))
    }

    /// Rename the active session (validated, persisted).
    pub fn rename_active(&mut self, name: &str) -> Result<()> {
        let name = crate::application::validate::name(name).map_err(Error::System)?;
        self.adapter.rename_sel(&name);
        Ok(())
    }

    /// Delete the session named `name` (find + select + delete).
    pub fn delete_named(&mut self, name: &str) -> Result<()> {
        let idx = self
            .find(name)
            .ok_or_else(|| Error::System(format!("session not found: {name}")))?;
        self.adapter.select(idx);
        self.adapter.delete_sel();
        Ok(())
    }

    /// Serialize session `name` to JSON and write it to `out`, or
    /// `<data>/exports/<name>.json` when `out` is `None`.
    pub fn export_named(
        &self,
        name: &str,
        data_dir: &Path,
        out: Option<&Path>,
    ) -> Result<PathBuf> {
        let idx = self
            .find(name)
            .ok_or_else(|| Error::System(format!("session not found: {name}")))?;
        let sess = &self.sessions()[idx];
        let json = serde_json::to_string_pretty(sess)
            .map_err(|e| Error::System(format!("export encode: {e}")))?;
        let path = match out {
            Some(p) => p.to_path_buf(),
            None => {
                let _ = std::fs::create_dir_all(paths::exports_dir(data_dir));
                paths::exports_dir(data_dir).join(format!("{}.json", safe_name(&sess.name)))
            }
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&path, json)?;
        Ok(path)
    }

    /// Import session(s) from a JSON file — accepts a single
    /// `AgentSession` object or an array. Existing names are replaced.
    /// Returns the imported session names.
    pub fn import_session(&mut self, file: &Path) -> Result<Vec<String>> {
        let text = std::fs::read_to_string(file)?;
        let sessions: Vec<AgentSession> =
            serde_json::from_str::<Vec<AgentSession>>(&text)
                .or_else(|_| {
                    serde_json::from_str::<AgentSession>(&text).map(|s| vec![s])
                })
                .map_err(|e| {
                    Error::System(format!("import parse: {e}"))
                })?;
        if sessions.is_empty() {
            return Err(Error::System("import file has no sessions".into()));
        }
        let names: Vec<String> = sessions.iter().map(|s| s.name.clone()).collect();
        for sess in sessions {
            if sess.name.trim().is_empty() {
                return Err(Error::System("imported session has empty name".into()));
            }
            self.adapter.upsert_session(sess);
        }
        Ok(names)
    }

    /// Set the active session's working-dir override (`--cwd`).
    pub fn set_work_dir(&mut self, dir: &Path) {
        self.adapter.set_work_dir(dir);
    }

    /// Per-session usage stats (`stats` command). `name` filters to a
    /// single session; `None` returns all. Token counts are `None` —
    /// the backend does not report usage.
    #[must_use]
    pub fn stats(&self, name: Option<&str>) -> Vec<SessionStats> {
        let sessions: Vec<&AgentSession> = match name {
            Some(n) => self
                .find(n)
                .map(|i| vec![&self.sessions()[i]])
                .unwrap_or_default(),
            None => self.sessions().iter().collect(),
        };
        sessions
            .into_iter()
            .map(|s| {
                let mut user = 0;
                let mut agent = 0;
                let mut tool = 0;
                let mut chars = 0usize;
                for m in &s.log {
                    chars += m.text.len();
                    match m.role.as_str() {
                        "user" => user += 1,
                        "agent" => agent += 1,
                        "tool" => tool += 1,
                        _ => {}
                    }
                }
                SessionStats {
                    name: s.name.clone(),
                    dir: s.dir.clone(),
                    work_dir: s.work_dir().to_path_buf(),
                    messages: s.log.len(),
                    user,
                    agent,
                    tool,
                    chars,
                    tokens: None,
                    last_at: s.last_at(),
                }
            })
            .collect()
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

/// Filesystem-safe session name for export filenames.
fn safe_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Write `sess`'s log as markdown into `dir` (`<name>.md`).
pub fn export_session(sess: &AgentSession, dir: &Path) -> PathBuf {
    let _ = std::fs::create_dir_all(dir);
    let safe = safe_name(&sess.name);
    let path = dir.join(format!("{safe}.md"));
    let mut md = format!("# {}\n\n", sess.name);
    for m in &sess.log {
        md.push_str(&format!("**{}** · {}\n\n{}\n\n", m.role, m.at, m.text));
    }
    let _ = std::fs::write(&path, md);
    path
}
