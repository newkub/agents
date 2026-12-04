//! Process plumbing for [`super::lsp`] — `.tui.toml` `[lsp]` parsing
//! and server spawning. Split out to keep `lsp.rs` under 250 lines.

use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicU64;
use std::sync::Mutex;
use std::thread;

use super::lsp::{DiagMap, RespMap, Server};
use super::lsp_proto;

/// Parse `[lsp]` section: `ext = "command args..."` per line.
pub(super) fn parse_config(text: &str) -> HashMap<String, String> {
    let mut in_lsp = false;
    let mut out = HashMap::new();
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_lsp = t == "[lsp]";
            continue;
        }
        if !in_lsp {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            let key = k.trim().trim_matches('"').to_lowercase();
            let val = v.trim().trim_matches('"');
            if !key.is_empty() && !val.is_empty() {
                out.insert(key, val.to_string());
            }
        }
    }
    out
}

/// Spawn a language server process; reader thread routes its stdout.
pub(super) fn spawn(spec: &str, diags: DiagMap, responses: RespMap) -> Option<Server> {
    let mut it = spec.split_whitespace();
    let cmd = it.next()?;
    let args: Vec<&str> = it.collect();
    let mut child = Command::new(cmd)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let server = Server {
        stdin: Mutex::new(stdin),
        next_id: AtomicU64::new(1),
        initialized: Mutex::new(false),
        _child: child,
    };
    thread::spawn(move || lsp_proto::reader_loop(stdout, diags, responses));
    Some(server)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lsp_section() {
        let cfg = "[lsp]\nrs = \"rust-analyzer\"\npy = \"pylsp\"\n\n[other]\nx = 1\n";
        let m = parse_config(cfg);
        assert_eq!(m["rs"], "rust-analyzer");
        assert_eq!(m["py"], "pylsp");
        assert!(!m.contains_key("x"));
    }
}
