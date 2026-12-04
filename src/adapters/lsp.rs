//! Minimal custom LSP client — spawns user-configured language servers
//! from `.tui.toml` and surfaces `publishDiagnostics` in the
//! inspector pane plus `textDocument/completion` in the preview
//! editor. No async runtime: one reader thread per server, results
//! land in shared maps the UI polls.
//!
//! Config (`.tui.toml` in the repo root or cwd):
//! ```toml
//! [lsp]
//! rs = "rust-analyzer"
//! py = "pylsp"
//! ts = "typescript-language-server --stdio"
//! ```

use std::collections::HashMap;

use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin};
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::{lsp_proto, lsp_spawn};

/// One diagnostic as shown in the inspector.
#[derive(Debug, Clone)]
pub struct Diagnostic {
    /// 0-based line.
    pub line: u32,
    /// 1=Error 2=Warning 3=Info 4=Hint.
    pub severity: u8,
    /// Message text.
    pub message: String,
}

pub(super) type DiagMap = Arc<Mutex<HashMap<PathBuf, Vec<Diagnostic>>>>;
/// Request-id → `result` payload for client→server requests.
pub(super) type RespMap = Arc<Mutex<HashMap<u64, Value>>>;

pub(crate) struct Server {
    pub(super) stdin: Mutex<ChildStdin>,
    pub(super) next_id: AtomicU64,
    pub(super) initialized: Mutex<bool>,
    pub(super) _child: Child,
}

/// LSP manager — lazily spawns one server per configured extension.
#[derive(Default)]
pub struct LspManager {
    /// ext (no dot, lowercase) → command line.
    specs: HashMap<String, String>,
    servers: Mutex<HashMap<String, Arc<Server>>>,
    /// Shared diagnostics map — reader threads write, UI reads.
    diags: DiagMap,
    /// Shared request responses — reader threads write, UI polls.
    responses: RespMap,
    /// path → last sent document version (didOpen/didChange sync).
    opened: Mutex<HashMap<PathBuf, u64>>,
}

impl LspManager {
    /// Load `.tui.toml` from `dir` (walks up to filesystem root).
    #[must_use]
    pub fn load(dir: &Path) -> Self {
        let mut mgr = Self::default();
        let mut cur = Some(dir);
        while let Some(d) = cur {
            let cfg = d.join(".tui.toml");
            if let Ok(text) = std::fs::read_to_string(&cfg) {
                mgr.specs = lsp_spawn::parse_config(&text);
                break;
            }
            cur = d.parent();
        }
        mgr
    }

    /// Whether any server is configured.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    /// Get-or-spawn the server for `ext`.
    fn server_for(&self, ext: &str) -> Option<Arc<Server>> {
        let spec = self.specs.get(ext)?.clone();
        let mut map = self.servers.lock().unwrap();
        if let Some(s) = map.get(ext) {
            return Some(s.clone());
        }
        let server = Arc::new(lsp_spawn::spawn(
            &spec,
            self.diags.clone(),
            self.responses.clone(),
        )?);
        map.insert(ext.to_string(), server.clone());
        Some(server)
    }

    fn ensure_init(&self, server: &Server) {
        if !*server.initialized.lock().unwrap() {
            lsp_proto::send(server, "initialize", lsp_proto::initialize_params());
            lsp_proto::send(server, "initialized", json!({}));
            *server.initialized.lock().unwrap() = true;
        }
    }

    /// didOpen on first sight of `path`, didChange (full text) after.
    fn sync_doc(&self, server: &Server, path: &Path, text: &str, lang: &str) {
        let uri = lsp_proto::path_to_uri(path);
        let version = {
            let mut opened = self.opened.lock().unwrap();
            let v = opened.entry(path.to_path_buf()).or_insert(0);
            *v += 1;
            *v
        };
        if version == 1 {
            lsp_proto::send(
                server,
                "textDocument/didOpen",
                json!({
                    "textDocument": {
                        "uri": uri, "languageId": lang,
                        "version": version, "text": text,
                    }
                }),
            );
        } else {
            lsp_proto::send(
                server,
                "textDocument/didChange",
                json!({
                    "textDocument": {"uri": uri, "version": version},
                    "contentChanges": [{"text": text}],
                }),
            );
        }
    }

    /// Notify the manager that `path` is the selected file — sends
    /// `didOpen` (spawning the server on first use).
    pub fn open_file(&self, path: &Path) {
        let Some(ext) = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
        else {
            return;
        };
        let Some(server) = self.server_for(&ext) else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        self.ensure_init(&server);
        self.sync_doc(&server, path, &text, lsp_proto::language_id(&ext));
    }

    /// Send `textDocument/completion` at (`line`, `col`) — 0-based,
    /// `col` in characters. `text` is the *current buffer* so unsaved
    /// edits are what the server completes against. Returns the
    /// request id to pass to [`Self::poll_completion`], or `None` when
    /// no server is configured/spawnable.
    pub fn request_completion(&self, path: &Path, line: u32, col: u32, text: &str) -> Option<u64> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)?;
        let server = self.server_for(&ext)?;
        self.ensure_init(&server);
        self.sync_doc(&server, path, text, lsp_proto::language_id(&ext));
        let id = lsp_proto::send(
            &server,
            "textDocument/completion",
            json!({
                "textDocument": {"uri": lsp_proto::path_to_uri(path)},
                "position": {"line": line, "character": col},
            }),
        );
        (id > 0).then_some(id)
    }

    /// Non-blocking poll for a completion response; `Some(labels)`
    /// once the server answers (empty vec = no completions), `None`
    /// while still pending.
    #[must_use]
    pub fn poll_completion(&self, id: u64) -> Option<Vec<String>> {
        let result = self.responses.lock().unwrap().remove(&id)?;
        Some(lsp_proto::completion_labels(&result))
    }

    /// Diagnostics for `path` (empty when none/server absent).
    #[must_use]
    pub fn diagnostics(&self, path: &Path) -> Vec<Diagnostic> {
        self.diags
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_roundtrip() {
        let p = PathBuf::from(r"D:\repo\src\main.rs");
        let uri = lsp_proto::path_to_uri(&p);
        assert!(uri.starts_with("file:///"));
        assert_eq!(lsp_proto::uri_to_path(&uri), p);
    }
}
