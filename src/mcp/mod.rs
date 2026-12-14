//! MCP server — JSON-RPC 2.0 over stdio (newline-delimited messages).
//!
//! Same transport shape as `apps/files`' MCP server. Session operations
//! go through the same `AgentsUseCase`/`AgentManager` the CLI uses.
//! Streaming `send` is intentionally not exposed — MCP is
//! request/response, and agent runs are long-lived event streams.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::adapters::agent::AgentManager;
use crate::application::agents::AgentsUseCase;
use crate::application::paths;

const PROTOCOL_VERSION: &str = "2024-11-05";

fn build_uc(data_dir: &std::path::Path) -> AgentsUseCase<AgentManager> {
	let work = std::env::current_dir().unwrap_or_else(|_| data_dir.to_path_buf());
	AgentsUseCase::new(AgentManager::load(data_dir, &work))
}

/// Serve MCP on stdin/stdout until EOF. Blocking; returns on stdin close.
pub fn serve() -> std::result::Result<(), String> {
	let stdin = std::io::stdin();
	let mut out = std::io::stdout().lock();
	for line in stdin.lock().lines() {
		let line = line.map_err(|e| format!("stdin: {e}"))?;
		let line = line.trim();
		if line.is_empty() {
			continue;
		}
		match serde_json::from_str::<Value>(line) {
			Ok(req) => handle(&req, &mut out),
			Err(e) => respond_err(&mut out, Value::Null, -32700, &format!("parse error: {e}")),
		}
	}
	Ok(())
}

fn handle(req: &Value, out: &mut impl Write) {
	let id = req.get("id").cloned();
	let method = req.get("method").and_then(Value::as_str).unwrap_or("");
	let Some(id) = id else { return };

	let result = match method {
		"initialize" => Ok(json!({
			"protocolVersion": PROTOCOL_VERSION,
			"capabilities": { "tools": {} },
			"serverInfo": { "name": "agents", "version": env!("CARGO_PKG_VERSION") },
		})),
		"ping" => Ok(json!({})),
		"tools/list" => Ok(json!({ "tools": tools() })),
		"tools/call" => {
			let params = req.get("params").cloned().unwrap_or(Value::Null);
			call_tool(&params)
		}
		_ => {
			respond_err(out, id, -32601, &format!("method not found: {method}"));
			return;
		}
	};
	match result {
		Ok(v) => respond_ok(out, id, v),
		Err(e) => respond_err(out, id, -32602, &e),
	}
}

fn respond_ok(out: &mut impl Write, id: Value, result: Value) {
	let msg = json!({ "jsonrpc": "2.0", "id": id, "result": result });
	let _ = writeln!(out, "{msg}");
	let _ = out.flush();
}

fn respond_err(out: &mut impl Write, id: Value, code: i64, message: &str) {
	let msg = json!({
		"jsonrpc": "2.0",
		"id": id,
		"error": { "code": code, "message": message },
	});
	let _ = writeln!(out, "{msg}");
	let _ = out.flush();
}

fn str_arg<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
	args.get(key)
		.and_then(Value::as_str)
		.ok_or_else(|| format!("missing argument '{key}'"))
}

fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
	args.get(key).and_then(Value::as_str)
}

fn tool_result(v: Value) -> Value {
	json!({
		"content": [{ "type": "text", "text": v.to_string() }],
	})
}

fn call_tool(params: &Value) -> std::result::Result<Value, String> {
	let name = params
		.get("name")
		.and_then(Value::as_str)
		.ok_or_else(|| "missing tool name".to_string())?;
	let args = params.get("arguments").cloned().unwrap_or(json!({}));
	let dir_arg = opt_str(&args, "data_dir").map(PathBuf::from);
	let dir = paths::data_dir(dir_arg.as_deref());
	let mut uc = build_uc(&dir);

	let value = match name {
		"agents_sessions" => {
			let sessions = uc.sessions();
			json!({ "sessions": serde_json::to_value(sessions).unwrap_or(Value::Null) })
		}
		"agents_stats" => {
			let name = opt_str(&args, "name");
			let stats = uc.stats(name);
			json!({ "stats": serde_json::to_value(&stats).unwrap_or(Value::Null) })
		}
		"agents_new" => {
			let name = str_arg(&args, "name")?;
			let work = opt_str(&args, "dir").map(PathBuf::from);
			let idx = uc
				.create_session(name, work.as_deref().unwrap_or(dir.as_path()))
				.map_err(|e| e.to_string())?;
			json!({ "created": name, "index": idx })
		}
		_ => return Err(format!("unknown tool: {name}")),
	};
	Ok(tool_result(value))
}

fn tools() -> Vec<Value> {
	vec![
		json!({"name":"agents_sessions","description":"List agent sessions","inputSchema":{"type":"object","properties":{"data_dir":{"type":"string"}}}}),
		json!({"name":"agents_stats","description":"Session statistics, optionally one session","inputSchema":{"type":"object","properties":{"name":{"type":"string"},"data_dir":{"type":"string"}}}}),
		json!({"name":"agents_new","description":"Create a new agent session","inputSchema":{"type":"object","properties":{"name":{"type":"string"},"dir":{"type":"string","description":"Working dir (default data dir)"},"data_dir":{"type":"string"}},"required":["name"]}}),
	]
}
