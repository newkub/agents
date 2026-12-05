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
