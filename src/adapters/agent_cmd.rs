//! Agent command resolution + one-shot runner — `cli-agents.toml`
//! `[agents]` config (legacy `.tui.toml` still read),
//! `[agents.templates]` prompts, and the `{alias}`/`{msg}`/`{model}`
//! subprocess runner (split from `agent_run.rs`).

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use crate::shared::kernel::{Error, Result};

/// Config filenames checked per ancestor dir, in order.
const CONFIG_FILES: &[&str] = &["cli-agents.toml", ".tui.toml"];

/// First existing config file walking up from `root`.
fn config_file(root: &Path) -> Option<std::path::PathBuf> {
    for d in root.ancestors() {
        for name in CONFIG_FILES {
            let p = d.join(name);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// `[agents]` section lines of the resolved config, if any.
fn agents_section(root: &Path) -> Vec<String> {
    let Some(cfg) = config_file(root) else {
        return vec![];
    };
    let Ok(text) = std::fs::read_to_string(&cfg) else {
        return vec![];
    };
    let mut out = vec![];
    let mut in_agents = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_agents = t == "[agents]";
            continue;
        }
        if in_agents {
            out.push(t.to_string());
        }
    }
    out
}

/// `[agents.templates]` section lines of the resolved config.
fn templates_section(root: &Path) -> Vec<String> {
    let Some(cfg) = config_file(root) else {
        return vec![];
    };
    let Ok(text) = std::fs::read_to_string(&cfg) else {
        return vec![];
    };
    let mut out = vec![];
    let mut in_tpl = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_tpl = t == "[agents.templates]";
            continue;
        }
        if in_tpl {
            out.push(t.to_string());
        }
    }
    out
}

/// Resolve the agent command: `cli-agents.toml` `[agents] cmd` walking
/// up from `root` (legacy `.tui.toml` fallback), else zeroclaw default.
pub fn agent_cmd(root: &Path) -> String {
    for line in agents_section(root) {
        if let Some(v) = line.strip_prefix("cmd") {
            if let Some(val) = v.trim_start().strip_prefix('=') {
                let val = val.trim().trim_matches('"').trim_matches('\'');
                if !val.is_empty() {
                    return val.to_string();
                }
            }
        }
    }
    "zeroclaw agent -a {alias} -m {msg}".into()
}

/// `[agents] allow` entries — permission allowlist patterns.
/// Syntax: `allow = ["cargo *", "git status"]` (TOML-ish array) or
/// `allow = "cmd"` (single pattern); multiple `allow` lines accumulate.
/// Matching semantics ([`allow_match`]): a pattern is either an exact
/// string match or a prefix glob — a trailing `*` matches any command
/// starting with the preceding text (`"cargo *"` matches
/// `"cargo build --release"`). `"*"` alone allows everything.
pub fn agent_allow(root: &Path) -> Vec<String> {
    let mut out = vec![];
    for line in agents_section(root) {
        let Some(v) = line.strip_prefix("allow") else {
            continue;
        };
        let Some(val) = v.trim_start().strip_prefix('=') else {
            continue;
        };
        let val = val.trim();
        if let Some(inner) = val.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            for part in inner.split(',') {
                let p = part.trim().trim_matches('"').trim_matches('\'');
                if !p.is_empty() {
                    out.push(p.to_string());
                }
            }
        } else {
            let p = val.trim_matches('"').trim_matches('\'');
            if !p.is_empty() {
                out.push(p.to_string());
            }
        }
    }
    out
}

/// Does any allowlist pattern match `text`? Exact match, `"*"`
/// match-all, or trailing-`*` prefix glob (whitespace-normalized).
pub fn allow_match(patterns: &[String], text: &str) -> bool {
    let t = text.trim();
    patterns.iter().any(|p| {
        let p = p.trim();
        if p == "*" || p == t {
            return true;
        }
        if let Some(prefix) = p.strip_suffix('*') {
            let prefix = prefix.trim_end();
            return !prefix.is_empty() && t.starts_with(prefix);
        }
        false
    })
}

/// Expand `{input}`/`{cwd}`/`{alias}` in a prompt template.
pub fn expand_template(tpl: &str, input: &str, cwd: &Path, alias: &str) -> String {
    tpl.replace("{input}", input)
        .replace("{cwd}", &cwd.display().to_string())
        .replace("{alias}", alias)
}

/// `[agents.templates]` entries — `name = "prompt"`.
/// Tokens `{input}`/`{cwd}`/`{alias}` are expanded by the caller.
pub fn agent_templates(root: &Path) -> Vec<(String, String)> {
    let mut out = vec![];
    for line in templates_section(root) {
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim().trim_matches('"').trim_matches('\'');
            if !v.is_empty() {
                out.push((k.trim().to_string(), v.to_string()));
            }
        }
    }
    out
}

/// Expand `{alias}`/`{msg}`/`{model}` and run the command in `dir`,
/// returning stdout. 120s timeout.
pub(crate) fn run_agent(cmd: &str, alias: &str, msg: &str, dir: &Path) -> Result<String> {
    let expanded = cmd
        .replace("{alias}", alias)
        .replace("{msg}", msg)
        .replace("{model}", "");
    let mut parts = expanded.split_whitespace();
    let Some(program) = parts.next() else {
        return Err(Error::System("empty agent cmd".into()));
    };
    let args: Vec<&str> = parts.collect();
    let mut child = Command::new(program)
        .args(&args)
        .current_dir(dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| Error::System(format!("agent spawn: {e}")))?;
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Ok(None) => {
                let _ = child.kill();
                return Err(Error::System("agent timeout".into()));
            }
            Err(e) => return Err(Error::System(e.to_string())),
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|e| Error::System(e.to_string()))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(Error::System(format!("agent failed: {}", err.trim())));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
