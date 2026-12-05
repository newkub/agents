//! Agent streaming send — `send_async` spawns a background thread that
//! streams `AgentEvent`s (ACP deltas when available, else the one-shot
//! command runner) and `cancel` kills the in-flight run. Split from
//! `agent_chat.rs` (synchronous log ops) to stay small.

use std::sync::mpsc::Receiver;

use super::agent::AgentManager;
use super::agent_run::{acp_connect, acp_prompt_stream, AgentEvent};
use crate::shared::kernel::{Error, Result};

impl AgentManager {
    /// Send `msg` on a background thread; returns the event receiver.
    /// The user message is appended synchronously; agent output arrives
    /// as `AgentEvent::{Delta,Tool,Done}` and must be folded into the
    /// log via `push_delta`/`push_tool`/`push_reply` (the use case's
    /// `apply_event` does this).
    ///
    /// Prefers the ZeroClaw ACP protocol (persistent sessions, streamed
    /// deltas, permission prompts); falls back to the one-shot `{alias}`
    /// command template when ACP is disabled or unavailable.
    pub fn send_async(&mut self, msg: &str) -> Result<Receiver<AgentEvent>> {
        let Some(sess) = self.sessions.get(self.sel) else {
            return Err(Error::System("no session".into()));
        };
        let name = sess.name.clone();
        let dir = sess.work_dir().to_path_buf();
        self.send_user(msg)?;
        self.busy = true;
        self.status = "sending…".into();

        let (tx, rx) = std::sync::mpsc::channel::<AgentEvent>();

        // ACP path — persistent `zeroclaw acp` client, streamed deltas.
        if self.acp_enabled && !self.acp_dead {
            if self.acp.is_none() {
                match acp_connect(&self.state_dir.join("acp_sessions.json")) {
                    Ok(pool) => {
                        self.acp = Some(std::sync::Arc::new(std::sync::Mutex::new(pool)));
                    }
                    Err(e) => {
                        self.acp_dead = true;
                        self.status =
                            format!("acp unavailable ({e}) — one-shot fallback");
                    }
                }
            }
            if let Some(pool) = self.acp.clone() {
                let name = name.clone();
                let dir = dir.clone();
                let msg = msg.to_string();
                std::thread::spawn(move || {
                    let reply = match acp_prompt_stream(&pool, &name, &msg, &dir, &tx) {
                        Ok(out) => out.trim().to_string(),
                        Err(e) => format!("⚠ {e}"),
                    };
                    let _ = tx.send(AgentEvent::Done(reply));
                });
                return Ok(rx);
            }
        }

        // One-shot fallback — `{alias}`/`{msg}`/`{model}` subprocess.
        let cmd = self.cmd_resolved();
        let msg = msg.to_string();
        std::thread::spawn(move || {
            let reply = match super::agent_cmd::run_agent(&cmd, &name, &msg, &dir) {
                Ok(out) => out.trim().to_string(),
                Err(e) => format!("⚠ {e}"),
            };
            let _ = tx.send(AgentEvent::Done(reply));
        });
        Ok(rx)
    }

    /// Cancel the in-flight run — kills the ACP child (the background
    /// thread reports the error and the stream ends). One-shot runs
    /// can't be killed; their result is discarded by the caller.
    pub fn cancel(&mut self) {
        if !self.busy {
            self.status = "nothing running".into();
            return;
        }
        if let Some(pool) = &self.acp {
            if let Ok(mut p) = pool.lock() {
                p.client.kill();
            }
        }
        // Dropping the pool forces a fresh `zeroclaw acp` next send.
        self.acp = None;
        self.busy = false;
        self.stream_open = false;
        self.status = "cancelled".into();
    }

    /// Append a finished agent reply and clear the busy flag.
    /// (Wraps `push_reply` so `busy` tracking lives next to `send_async`.)
    pub fn finish_reply(&mut self, text: String) {
        self.busy = false;
        self.push_reply(text);
    }
}

