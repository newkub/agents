//! ACP wire protocol helpers — newline-delimited JSON-RPC 2.0 encoding
//! and `session/update` text-delta extraction. Pure functions only; the
//! subprocess plumbing lives in `acp.rs`.
//!
//! Wire format (docs.zeroclaw.com): one JSON-RPC 2.0 message per line
//! on the child's stdin/stdout. Requests carry `id`, notifications do
//! not. `session/prompt` streams `session/update` notifications before
//! its result arrives.

use serde_json::{json, Value};

use crate::shared::kernel::{Error, Result};

/// Encode a JSON-RPC request as a single NDJSON line (with `\n`).
#[must_use]
pub(crate) fn request(id: u64, method: &str, params: Value) -> String {
    let msg = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
    format!("{msg}\n")
}

/// Encode a JSON-RPC notification (no `id`) as a single NDJSON line.
#[cfg(test)]
#[must_use]
pub(crate) fn notification(method: &str, params: Value) -> String {
    let msg = json!({"jsonrpc":"2.0","method":method,"params":params});
    format!("{msg}\n")
}

/// Parse one NDJSON line into a JSON value. Blank lines are an error;
/// callers should skip them before calling.
pub(crate) fn parse_line(line: &str) -> Result<Value> {
    let t = line.trim();
    if t.is_empty() {
        return Err(Error::System("acp: empty line".into()));
    }
    serde_json::from_str::<Value>(t).map_err(|e| Error::System(format!("acp parse: {e}")))
}

/// Extract assistant text from a parsed message, if it is a
/// `session/update` notification carrying a text delta. Handles both
/// `params.update.content.text` and `params.content.text` shapes.
#[must_use]
pub(crate) fn session_update_text(msg: &Value) -> Option<String> {
    if msg.get("method").and_then(Value::as_str) != Some("session/update") {
        return None;
    }
    let params = msg.get("params")?;
    // Common shapes, most specific first.
    for path in [
        &["update", "content", "text"][..],
        &["content", "text"][..],
        &["update", "text"][..],
    ] {
        let mut cur = params;
        let mut missing = false;
        for key in path {
            match cur.get(*key) {
                Some(v) => cur = v,
                None => {
                    missing = true;
                    break;
                }
            }
        }
        if missing {
            continue;
        }
        if let Some(s) = cur.as_str() {
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

/// Extract a human-readable tool-call line from a `session/update`
/// notification (`tool_call` / `tool_call_update` kinds). Returns
/// `None` for text/other updates.
#[must_use]
pub(crate) fn session_update_tool(msg: &Value) -> Option<String> {
    if msg.get("method").and_then(Value::as_str) != Some("session/update") {
        return None;
    }
    let upd = msg
        .pointer("/params/update")
        .or_else(|| msg.get("params"))?;
    let kind = upd
        .get("sessionUpdate")
        .and_then(Value::as_str)
        .unwrap_or("");
    if !kind.contains("tool_call") {
        return None;
    }
    let title = upd["title"]
        .as_str()
        .or_else(|| upd["kind"].as_str())
        .unwrap_or("tool call");
    let status = upd["status"].as_str().unwrap_or("");
    Some(if status.is_empty() {
        format!("⚙ {title}")
    } else {
        format!("⚙ {title} ({status})")
    })
}

/// An agent→client `session/request_permission` request.
pub(crate) struct PermissionReq {
    /// JSON-RPC id to answer.
    pub id: Value,
    /// Human-readable action being approved.
    pub title: String,
    /// `(optionId, label)` pairs from `params.options`.
    pub options: Vec<(String, String)>,
}

/// Extract a permission request from an agent→client message, if any.
#[must_use]
pub(crate) fn permission_request(msg: &Value) -> Option<PermissionReq> {
    if msg.get("method").and_then(Value::as_str) != Some("session/request_permission") {
        return None;
    }
    let id = msg.get("id")?.clone();
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let title = params["title"]
        .as_str()
        .or_else(|| params["toolCall"]["title"].as_str())
        .or_else(|| params["toolCall"]["kind"].as_str())
        .unwrap_or("agent requests permission")
        .to_string();
    let mut options = Vec::new();
    if let Some(arr) = params["options"].as_array() {
        for o in arr {
            let oid = o["optionId"]
                .as_str()
                .or_else(|| o["id"].as_str())
                .unwrap_or("")
                .to_string();
            let name = o["name"]
                .as_str()
                .or_else(|| o["title"].as_str())
                .unwrap_or(&oid)
                .to_string();
            if !oid.is_empty() {
                options.push((oid, name));
            }
        }
    }
    Some(PermissionReq { id, title, options })
}

/// Response to a permission request — `Some(option_id)` selects an
/// option, `None` cancels.
#[must_use]
pub(crate) fn permission_response(id: &Value, option: Option<&str>) -> String {
    let outcome = match option {
        Some(oid) => json!({"outcome":{"outcome":"selected","optionId":oid}}),
        None => json!({"outcome":{"outcome":"cancelled"}}),
    };
    format!("{}\n", json!({"jsonrpc":"2.0","id":id,"result":outcome}))
}

/// Build a JSON-RPC response to an agent→client request (a message
/// carrying both `method` and `id`). `session/request_permission`
/// gets a `cancelled` outcome (safe default — supervised mode);
/// unknown methods get a `-32601` method-not-found error.
#[must_use]
pub(crate) fn agent_request_response(msg: &Value) -> Option<String> {
    let id = msg.get("id")?.clone();
    let method = msg.get("method")?.as_str()?;
    let resp = if method == "session/request_permission" {
        json!({
            "jsonrpc":"2.0","id":id,
            "result":{"outcome":{"outcome":"cancelled"}}
        })
    } else {
        json!({
            "jsonrpc":"2.0","id":id,
            "error":{"code":-32601,"message":"method not found"}
        })
    };
    Some(format!("{resp}\n"))
}
