//! ACP session-level calls — `session/new`, `session/prompt`
//! (buffered + streaming), `session/resume`, `session/close`.
//! Split from `acp.rs` to keep files small; all go through
//! [`AcpClient::call`].

use serde_json::json;

use super::acp::{AcpClient, ApprovalPrompt};
use crate::shared::kernel::{Error, Result};
use std::path::Path;
use std::time::Duration;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

impl AcpClient {
    /// `session/new` — returns the new `sessionId`.
    pub fn new_session(&mut self, alias: Option<&str>, cwd: Option<&Path>) -> Result<String> {
        let mut params = json!({});
        if let Some(a) = alias {
            params["agentAlias"] = json!(a);
        }
        if let Some(c) = cwd {
            params["cwd"] = json!(c.to_string_lossy());
        }
        let (result, _) = self.call("session/new", params, DEFAULT_TIMEOUT, None, None, None)?;
        result["sessionId"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| Error::System("acp: session/new missing sessionId".into()))
    }

    /// `session/prompt` — returns the concatenated `session/update`
    /// text deltas streamed before the result.
    pub fn prompt(&mut self, session_id: &str, msg: &str) -> Result<String> {
        let params = json!({
            "sessionId": session_id,
            "prompt": [{"type": "text", "text": msg}],
        });
        let (_, text) = self.call("session/prompt", params, DEFAULT_TIMEOUT, None, None, None)?;
        Ok(text)
    }

    /// `session/prompt` with live deltas — each `session/update` text
    /// chunk is forwarded to `sink` as it arrives. Permission requests
    /// are forwarded to `approvals` and answered interactively.
    pub fn prompt_stream(
        &mut self,
        session_id: &str,
        msg: &str,
        sink: &std::sync::mpsc::Sender<String>,
        approvals: &std::sync::mpsc::Sender<ApprovalPrompt>,
        tools: &std::sync::mpsc::Sender<String>,
    ) -> Result<String> {
        let params = json!({
            "sessionId": session_id,
            "prompt": [{"type": "text", "text": msg}],
        });
        let (_, text) = self.call(
            "session/prompt",
            params,
            DEFAULT_TIMEOUT,
            Some(sink),
            Some(approvals),
            Some(tools),
        )?;
        Ok(text)
    }

    /// `session/resume`.
    pub fn resume(&mut self, session_id: &str) -> Result<()> {
        let params = json!({"sessionId": session_id});
        self.call("session/resume", params, DEFAULT_TIMEOUT, None, None, None)
            .map(|_| ())
    }

    /// `session/close`.
    pub fn close_session(&mut self, session_id: &str) -> Result<()> {
        let params = json!({"sessionId": session_id});
        self.call("session/close", params, DEFAULT_TIMEOUT, None, None, None)
            .map(|_| ())
    }
}
