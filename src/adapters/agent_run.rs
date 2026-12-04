//! Agent ACP plumbing — `AcpPool` persistent client, per-session ids
//! persisted to `.tui/acp_sessions.json`, and streaming prompt events.
//! Command resolution + one-shot runner live in `agent_cmd.rs`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use crate::shared::kernel::{Error, Result};

/// Events streamed from a background agent run to the UI.
#[derive(Debug)]
pub(crate) enum AgentEvent {
    /// Incremental reply text (ACP `session/update` deltas).
    Delta(String),
    /// Permission request needing a user decision.
    Approval(super::acp::ApprovalPrompt),
    /// Agent tool-call status line (ACP `tool_call` updates).
    Tool(String),
    /// Final reply text (or `⚠ …` error) — ends the stream.
    Done(String),
}

/// Shared ZeroClaw ACP client + per-agent-session ACP session ids.
/// Lives behind `Arc<Mutex<…>>` in app state; only the background
/// send thread locks it. Ids persist to `store` so sessions resume
/// across app restarts.
pub(crate) struct AcpPool {
    pub client: super::acp::AcpClient,
    pub ids: HashMap<String, String>,
    /// Session ids already `session/resume`d this process.
    resumed: std::collections::HashSet<String>,
    /// JSON file persisting `name → sessionId`.
    store: std::path::PathBuf,
}

/// Spawn + `initialize` a ZeroClaw ACP client, loading persisted
/// session ids from `store` (`<root>/.tui/acp_sessions.json`).
pub(crate) fn acp_connect(store: &Path) -> Result<AcpPool> {
    let mut client = super::acp::AcpClient::spawn()?;
    client.connect()?;
    let ids = std::fs::read_to_string(store)
        .ok()
        .and_then(|t| serde_json::from_str::<HashMap<String, String>>(&t).ok())
        .unwrap_or_default();
    Ok(AcpPool {
        client,
        ids,
        resumed: std::collections::HashSet::new(),
        store: store.to_path_buf(),
    })
}

impl AcpPool {
    /// Resolve the ACP session id for `name`: resume a persisted id
    /// once per process, else `session/new`; persists new ids.
    fn session_id(&mut self, name: &str, dir: &Path) -> Result<String> {
        if let Some(sid) = self.ids.get(name).cloned() {
            if self.resumed.insert(name.to_string()) {
                // First use this process — try resume; on failure the
                // prompt path recreates the session anyway.
                let _ = self.client.resume(&sid);
            }
            return Ok(sid);
        }
        let sid = self.renew(name, dir)?;
        self.save_ids();
        Ok(sid)
    }

    /// Force a fresh `session/new` and persist the new id.
    fn renew(&mut self, name: &str, dir: &Path) -> Result<String> {
        let sid = self.client.new_session(Some(name), Some(dir))?;
        self.ids.insert(name.to_string(), sid.clone());
        Ok(sid)
    }

    fn save_ids(&self) {
        if let Ok(json) = serde_json::to_string(&self.ids) {
            if let Some(parent) = self.store.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&self.store, json);
        }
    }
}

/// Send `msg` through ACP, reusing the session id mapped to `name`.
/// Creates the ACP session lazily; recreates once on failure.
/// Streaming variant is [`acp_prompt_stream`].
#[allow(dead_code)]
pub(crate) fn acp_prompt(
    pool: &Mutex<AcpPool>,
    name: &str,
    msg: &str,
    dir: &Path,
) -> Result<String> {
    let mut p = pool.lock().map_err(|_| Error::System("acp lock".into()))?;
    let sid = p.session_id(name, dir)?;
    match p.client.prompt(&sid, msg) {
        Ok(text) => Ok(text),
        Err(e) => {
            // Session may have expired — recreate once.
            let s = p.renew(name, dir)?;
            p.save_ids();
            p.client.prompt(&s, msg).map_err(|_| e)
        }
    }
}

/// Streaming variant of [`acp_prompt`] — deltas go to `tx` as
/// `AgentEvent::Delta`; the returned full text becomes `Done`.
pub(crate) fn acp_prompt_stream(
    pool: &Mutex<AcpPool>,
    name: &str,
    msg: &str,
    dir: &Path,
    tx: &std::sync::mpsc::Sender<AgentEvent>,
) -> Result<String> {
    let mut p = pool.lock().map_err(|_| Error::System("acp lock".into()))?;
    let sid = p.session_id(name, dir)?;
    let delta_tx = tx.clone();
    let sink = std::sync::mpsc::channel::<String>();
    // Forward text deltas as AgentEvent::Delta on a helper thread so
    // `call`'s &Sender<String> sink stays simple.
    let fwd = std::thread::spawn(move || {
        while let Ok(d) = sink.1.recv() {
            if delta_tx.send(AgentEvent::Delta(d)).is_err() {
                break;
            }
        }
    });
    // Same forwarding for permission prompts → AgentEvent::Approval.
    let appr_tx = tx.clone();
    let (appr_out, appr_in) = std::sync::mpsc::channel::<super::acp::ApprovalPrompt>();
    let fwd_appr = std::thread::spawn(move || {
        while let Ok(p) = appr_in.recv() {
            if appr_tx.send(AgentEvent::Approval(p)).is_err() {
                break;
            }
        }
    });
    // Tool-call updates → AgentEvent::Tool.
    let tool_tx = tx.clone();
    let (tool_out, tool_in) = std::sync::mpsc::channel::<String>();
    let fwd_tool = std::thread::spawn(move || {
        while let Ok(t) = tool_in.recv() {
            if tool_tx.send(AgentEvent::Tool(t)).is_err() {
                break;
            }
        }
    });
    let res = p
        .client
        .prompt_stream(&sid, msg, &sink.0, &appr_out, &tool_out);
    drop(sink.0);
    drop(appr_out);
    drop(tool_out);
    let _ = fwd.join();
    let _ = fwd_appr.join();
    let _ = fwd_tool.join();
    match res {
        Ok(text) => Ok(text),
        Err(e) => {
            let s = p.renew(name, dir)?;
            p.save_ids();
            p.client.prompt(&s, msg).map_err(|_| e)
        }
    }
}
