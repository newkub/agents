//! Agent chat operations — user/agent message append, streaming deltas,
//! and the synchronous one-shot send (split from `agent.rs`).

use super::agent::{now, AgentManager, ChatMsg};
use crate::shared::kernel::Result;

impl AgentManager {
    /// Clear the active session's chat log.
    pub fn clear_log(&mut self) {
        if let Some(sess) = self.sessions.get_mut(self.sel) {
            sess.log.clear();
            self.stream_open = false;
            self.busy = false;
            self.save();
        }
    }

    /// Append only the user message (async reply arrives via
    /// `push_delta`/`push_reply`).
    pub fn send_user(&mut self, msg: &str) -> Result<()> {
        let Some(sess) = self.sessions.get_mut(self.sel) else {
            return Err(crate::shared::kernel::Error::System("no session".into()));
        };
        sess.log.push(ChatMsg {
            role: "user".into(),
            text: msg.to_string(),
            at: now(),
        });
        self.stream_open = false;
        self.save();
        Ok(())
    }

    /// Send `msg` synchronously; appends user+agent messages.
    pub fn send(&mut self, msg: &str) -> Result<()> {
        let Some(sess) = self.sessions.get_mut(self.sel) else {
            return Err(crate::shared::kernel::Error::System("no session".into()));
        };
        let name = sess.name.clone();
        let dir = sess.work_dir().to_path_buf();
        sess.log.push(ChatMsg {
            role: "user".into(),
            text: msg.to_string(),
            at: now(),
        });
        self.busy = true;
        let reply =
            match crate::adapters::agent_cmd::run_agent(&self.cmd_resolved(), &name, msg, &dir) {
                Ok(out) => out.trim().to_string(),
                Err(e) => format!("⚠ {e}"),
            };
        self.busy = false;
        let sess = &mut self.sessions[self.sel];
        sess.log.push(ChatMsg {
            role: "agent".into(),
            text: reply,
            at: now(),
        });
        self.save();
        Ok(())
    }

    /// Append an agent reply to the active session (async path).
    /// Replaces a trailing streaming placeholder when deltas arrived.
    pub fn push_reply(&mut self, text: String) {
        if let Some(sess) = self.sessions.get_mut(self.sel) {
            if self.stream_open && sess.log.last().is_some_and(|m| m.role == "agent") {
                if let Some(m) = sess.log.last_mut() {
                    m.text = text;
                }
            } else {
                sess.log.push(ChatMsg {
                    role: "agent".into(),
                    text,
                    at: now(),
                });
            }
            self.stream_open = false;
            self.save();
        }
    }

    /// Append a tool-call status line (ACP `tool_call` update) —
    /// rendered muted, kept out of the streaming reply text.
    pub fn push_tool(&mut self, line: &str) {
        let Some(sess) = self.sessions.get_mut(self.sel) else {
            return;
        };
        sess.log.push(ChatMsg {
            role: "tool".into(),
            text: line.to_string(),
            at: now(),
        });
        self.save();
    }

    /// Append a streaming text delta — opens an agent placeholder on
    /// first call, extends it afterwards. Not persisted until
    /// `push_reply`.
    pub fn push_delta(&mut self, delta: &str) {
        let Some(sess) = self.sessions.get_mut(self.sel) else {
            return;
        };
        if self.stream_open {
            if let Some(m) = sess.log.last_mut().filter(|m| m.role == "agent") {
                m.text.push_str(delta);
                return;
            }
        }
        sess.log.push(ChatMsg {
            role: "agent".into(),
            text: delta.to_string(),
            at: now(),
        });
        self.stream_open = true;
    }
}
