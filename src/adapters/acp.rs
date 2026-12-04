//! ACP client — spawns `zeroclaw acp` and speaks newline-delimited
//! JSON-RPC 2.0 over its stdio. The wire layer lives in `acp_proto.rs`.
//!
//! `connect()` performs the `initialize` handshake; `prompt()` streams
//! `session/update` notifications while waiting for the result.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::acp_proto;
use crate::shared::kernel::{Error, Result};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

/// A permission request surfaced to the UI. The ACP thread blocks
/// until the UI sends `Some(option_id)` or `None` (cancel) on
/// `respond`.
#[derive(Debug)]
pub struct ApprovalPrompt {
    /// What the agent wants to do.
    pub title: String,
    /// `(optionId, label)` choices.
    pub options: Vec<(String, String)>,
    /// UI → agent answer channel.
    pub respond: std::sync::mpsc::Sender<Option<String>>,
}

/// A live ACP session with the `zeroclaw acp` subprocess.
pub struct AcpClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    stderr: Option<JoinHandle<()>>,
    next_id: u64,
}

impl AcpClient {
    /// Spawn `zeroclaw acp` with piped stdio. Stderr is drained on a
    /// background thread so the child never blocks on a full pipe.
    pub fn spawn() -> Result<Self> {
        let mut child = Command::new("zeroclaw")
            .arg("acp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::System(format!("acp spawn: {e}")))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error::System("acp: stdin unavailable".into()))?;
        let stdout = child
            .stdout
            .take()
            .map(BufReader::new)
            .ok_or_else(|| Error::System("acp: stdout unavailable".into()))?;
        let stderr_pipe = child
            .stderr
            .take()
            .ok_or_else(|| Error::System("acp: stderr unavailable".into()))?;
        let stderr = std::thread::spawn(move || {
            // Drain to EOF; contents are only useful for debugging.
            let mut sink = std::io::sink();
            let _ = std::io::copy(&mut std::io::BufReader::new(stderr_pipe), &mut sink);
        });
        Ok(Self {
            child,
            stdin,
            stdout,
            stderr: Some(stderr),
            next_id: 1,
        })
    }

    /// `initialize` handshake — returns the result payload
    /// (`protocolVersion`, `agentCapabilities`, `agentInfo`,
    /// `_meta.zeroclaw`).
    pub fn connect(&mut self) -> Result<Value> {
        let params = json!({
            "protocolVersion": 1,
            "clientCapabilities": {},
            "clientInfo": {"name": "tui", "version": env!("CARGO_PKG_VERSION")},
        });
        let (result, _) = self.call("initialize", params, DEFAULT_TIMEOUT, None, None, None)?;
        Ok(result)
    }

    /// Send a request and read lines until the response with our id
    /// arrives. `session/update` notifications are collected into the
    /// returned text. JSON-RPC error responses become `Err`.
    /// Kill the subprocess — pending `call`s see stdout EOF and
    /// return an error. Used for user-initiated cancel.
    pub fn kill(&mut self) {
        let _ = self.child.kill();
    }

    pub(crate) fn call(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
        sink: Option<&std::sync::mpsc::Sender<String>>,
        approvals: Option<&std::sync::mpsc::Sender<ApprovalPrompt>>,
        tools: Option<&std::sync::mpsc::Sender<String>>,
    ) -> Result<(Value, String)> {
        let id = self.next_id;
        self.next_id += 1;
        self.stdin
            .write_all(acp_proto::request(id, method, params).as_bytes())?;
        self.stdin.flush()?;

        let deadline = Instant::now() + timeout;
        let mut text = String::new();
        let mut line = String::new();
        loop {
            if Instant::now() >= deadline {
                let _ = self.child.kill();
                return Err(Error::System(format!("acp: {method} timeout")));
            }
            line.clear();
            let n = self.stdout.read_line(&mut line)?;
            if n == 0 {
                return Err(Error::System("acp: agent closed stdout".into()));
            }
            let Ok(msg) = acp_proto::parse_line(&line) else {
                continue; // tolerate noise on the wire
            };
            // Permission request → surface to UI and block for the
            // user's choice (falls back to cancel when no UI attached).
            if let Some(req) = acp_proto::permission_request(&msg) {
                let choice = match approvals {
                    Some(tx) => {
                        let (rtx, rrx) = std::sync::mpsc::channel::<Option<String>>();
                        let _ = tx.send(ApprovalPrompt {
                            title: req.title.clone(),
                            options: req.options.clone(),
                            respond: rtx,
                        });
                        let left = deadline.saturating_duration_since(Instant::now());
                        rrx.recv_timeout(left.max(Duration::from_secs(1)))
                            .ok()
                            .flatten()
                    }
                    None => None,
                };
                let line = acp_proto::permission_response(&req.id, choice.as_deref());
                let _ = self.stdin.write_all(line.as_bytes());
                let _ = self.stdin.flush();
                continue;
            }
            // Other agent→client requests: answer so the agent never hangs.
            if let Some(resp) = acp_proto::agent_request_response(&msg) {
                let _ = self.stdin.write_all(resp.as_bytes());
                let _ = self.stdin.flush();
                continue;
            }
            if let Some(delta) = acp_proto::session_update_text(&msg) {
                if let Some(tx) = sink {
                    let _ = tx.send(delta.clone());
                }
                text.push_str(&delta);
            }
            if let (Some(line), Some(tx)) = (acp_proto::session_update_tool(&msg), tools) {
                let _ = tx.send(line);
            }
            if msg.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(err) = msg.get("error") {
                return Err(Error::System(format!("acp {method}: {err}")));
            }
            let result = msg.get("result").cloned().unwrap_or(Value::Null);
            return Ok((result, text));
        }
    }
}

impl Drop for AcpClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(h) = self.stderr.take() {
            let _ = h.join();
        }
    }
}
