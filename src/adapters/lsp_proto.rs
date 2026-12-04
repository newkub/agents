//! LSP wire protocol helpers — JSON-RPC framing, message handling,
//! URI/language-id mapping. Split from `lsp.rs` for the 250-line rule.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use serde_json::{json, Value};

use super::lsp::{DiagMap, Diagnostic, RespMap, Server};

/// Send a JSON-RPC message; returns the request id (0 for notifications).
pub(crate) fn send(server: &Server, method: &str, params: Value) -> u64 {
    // Requests get ids; notifications don't. `initialize`/`shutdown` are
    // requests despite having no `/`; `*Open`/`*Change`/`*Save` are not.
    let is_request = matches!(method, "initialize" | "shutdown")
        || (method.contains('/')
            && !method.ends_with("Open")
            && !method.ends_with("Change")
            && !method.ends_with("Save"));
    let id = if is_request {
        server.next_id.fetch_add(1, Ordering::Relaxed)
    } else {
        0
    };
    let msg = if id > 0 {
        json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
    } else {
        json!({"jsonrpc":"2.0","method":method,"params":params})
    };
    let body = msg.to_string();
    let mut stdin = server.stdin.lock().unwrap();
    let _ = write!(stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body);
    let _ = stdin.flush();
    id
}

pub(crate) fn reader_loop(stdout: impl Read + Send + 'static, diags: DiagMap, responses: RespMap) {
    let mut reader = BufReader::new(stdout);
    loop {
        let mut len = 0usize;
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => return,
                Ok(_) => {
                    let t = line.trim();
                    if t.is_empty() {
                        break;
                    }
                    if let Some(v) = t.strip_prefix("Content-Length:") {
                        len = v.trim().parse().unwrap_or(0);
                    }
                }
            }
        }
        if len == 0 {
            continue;
        }
        let mut buf = vec![0u8; len];
        if reader.read_exact(&mut buf).is_err() {
            return;
        }
        let Ok(msg) = serde_json::from_slice::<Value>(&buf) else {
            continue;
        };
        handle_message(msg, &diags, &responses);
    }
}

pub(crate) fn handle_message(msg: Value, diags: &DiagMap, responses: &RespMap) {
    // publishDiagnostics notification
    if msg.get("method").and_then(Value::as_str) == Some("textDocument/publishDiagnostics") {
        let params = &msg["params"];
        let uri = params["uri"].as_str().unwrap_or("");
        let path = uri_to_path(uri);
        let list: Vec<Diagnostic> = params["diagnostics"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|d| Diagnostic {
                        line: d["range"]["start"]["line"].as_u64().unwrap_or(0) as u32,
                        severity: d["severity"].as_u64().unwrap_or(1) as u8,
                        message: d["message"].as_str().unwrap_or("").to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        diags.lock().unwrap().insert(path, list);
    }
    // Response to a client request: has `id`, no `method`. Store the
    // `result` payload keyed by id; `poll_completion` drains it.
    if msg.get("method").is_none() {
        if let Some(id) = msg.get("id").and_then(Value::as_u64) {
            let result = msg.get("result").cloned().unwrap_or(Value::Null);
            responses.lock().unwrap().insert(id, result);
        }
    }
    // Server→client requests (id + method) get no reply — most servers
    // tolerate silence for workspace/configuration requests.
}

/// Extract completion item labels from a `textDocument/completion`
/// result — accepts both `CompletionList` (`{items:[...]}`) and a bare
/// array of `CompletionItem`s.
pub(crate) fn completion_labels(result: &Value) -> Vec<String> {
    let items = result
        .as_array()
        .or_else(|| result.get("items").and_then(Value::as_array))
        .cloned()
        .unwrap_or_default();
    items
        .iter()
        .filter_map(|it| {
            it.get("label")
                .or_else(|| it.get("insertText"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .take(100)
        .collect()
}

pub(crate) fn language_id(ext: &str) -> &'static str {
    match ext {
        "rs" => "rust",
        "py" => "python",
        "ts" | "tsx" => "typescript",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "go" => "go",
        "c" | "h" => "c",
        "cpp" | "cc" | "cxx" | "hpp" => "cpp",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "rb" => "ruby",
        "php" => "php",
        "swift" => "swift",
        "lua" => "lua",
        "sql" => "sql",
        "html" => "html",
        "css" | "scss" | "less" => "css",
        "json" => "json",
        "md" | "markdown" => "markdown",
        _ => "plaintext",
    }
}

pub(crate) fn path_to_uri(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    if let Some(rest) = s.strip_prefix('/') {
        format!("file:///{rest}")
    } else {
        format!("file:///{s}")
    }
}

pub(crate) fn uri_to_path(uri: &str) -> PathBuf {
    uri.strip_prefix("file:///")
        .or_else(|| uri.strip_prefix("file://"))
        .unwrap_or(uri)
        .replace('/', "\\")
        .trim_start_matches('\\')
        .into()
}

pub(crate) fn initialize_params() -> Value {
    json!({
        "processId": null,
        "rootUri": null,
        "capabilities": {
            "textDocument": {
                "publishDiagnostics": {"relatedInformation": true},
                "synchronization": {"didOpen": true, "didChange": true, "didSave": true},
                "completion": {"completionItem": {"snippetSupport": false}},
            }
        },
        "workspaceFolders": null,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_roundtrip() {
        let p = PathBuf::from(r"D:\repo\src\main.rs");
        let uri = path_to_uri(&p);
        assert!(uri.starts_with("file:///"));
        assert_eq!(uri_to_path(&uri), p);
    }

    #[test]
    fn completion_labels_shapes() {
        let list = json!({"isIncomplete": false, "items": [
            {"label": "foo", "kind": 6}, {"label": "bar"}, {"detail": "no label"}
        ]});
        assert_eq!(completion_labels(&list), ["foo", "bar"]);
        let arr = json!([{"insertText": "baz"}]);
        assert_eq!(completion_labels(&arr), ["baz"]);
        assert!(completion_labels(&Value::Null).is_empty());
    }
}
