//! Dev tools list — aggregates global packages from package managers
//! (cargo/npm/bun/scoop/winget/mise/brew/pipx, any OS) plus custom
//! `.tui.toml` `[tools]` entries: `name = "desc ;; cmd ;; update-cmd"`.

use std::path::Path;
use std::process::Command;

use crate::shared::kernel::{Error, Result};

use super::tools_sources as src;

/// One tool row.
#[derive(Debug, Clone)]
pub struct Tool {
    pub name: String,
    pub desc: String,
    /// Runnable command lines (first = `x` run target).
    pub commands: Vec<String>,
    /// Detected version (`--version` first line).
    pub version: String,
    /// Source label: cargo/npm/bun/scoop/winget/mise/brew/pipx/custom.
    pub source: String,
    /// Update command (empty = use source default).
    pub update: String,
    /// Install location hint (bin dir / package root).
    pub location: String,
}

/// Aggregated tool list.
#[derive(Debug, Default)]
pub struct ToolList {
    pub tools: Vec<Tool>,
    pub status: String,
}

impl ToolList {
    /// Scan all package managers + custom config under `root`.
    #[must_use]
    pub fn load(root: &Path) -> Self {
        let mut list = Self::default();
        let mut push = |source: &str, pkgs: Vec<src::Pkg>| {
            for p in pkgs {
                list.tools.push(Tool {
                    name: p.name.clone(),
                    desc: format!("{source} package"),
                    commands: vec![p.name.clone()],
                    version: p.version,
                    source: source.into(),
                    update: p.update,
                    location: crate::adapters::tools_sources::location_for(source, &p.name),
                });
            }
        };
        push("cargo", src::cargo());
        push("npm", src::npm());
        push("bun", src::bun());
        push("scoop", src::scoop());
        push("winget", src::winget());
        push("mise", src::mise());
        push("brew", src::brew());
        push("pipx", src::pipx());
        for t in custom_tools(root) {
            list.tools.push(t);
        }
        for t in list.tools.iter_mut() {
            if t.location.is_empty() {
                t.location = crate::adapters::tools_sources::location_for(&t.source, &t.name);
            }
        }
        list.tools.sort_by(|a, b| a.name.cmp(&b.name));
        list.status = format!("{} tools", list.tools.len());
        list
    }

    /// Probe `--version` for `idx`.
    pub fn check_version(&mut self, idx: usize) {
        let Some(t) = self.tools.get(idx) else { return };
        let cmd = t.commands.first().cloned().unwrap_or_default();
        if cmd.is_empty() {
            return;
        }
        self.tools[idx].version = probe_version(&cmd).unwrap_or_else(|_| "?".into());
    }

    /// Run update for `idx`; returns output tail.
    pub fn update(&self, idx: usize) -> Result<String> {
        let Some(t) = self.tools.get(idx) else {
            return Err(Error::System("no tool".into()));
        };
        let cmd = if t.update.is_empty() {
            return Err(Error::System("no update command".into()));
        } else {
            t.update.clone()
        };
        run_shell(&cmd, std::time::Duration::from_secs(300))
    }

    /// Run the tool's first command detached.
    pub fn run(&self, idx: usize) -> Result<()> {
        let Some(t) = self.tools.get(idx) else {
            return Err(Error::System("no tool".into()));
        };
        let Some(cmd) = t.commands.first() else {
            return Err(Error::System("no command".into()));
        };
        #[cfg(windows)]
        let status = Command::new("cmd")
            .args(["/c", "start", "", cmd])
            .spawn()
            .map(|_| ());
        #[cfg(not(windows))]
        let status = Command::new("sh").args(["-c", cmd]).spawn().map(|_| ());
        status.map_err(|e| Error::System(format!("run: {e}")))
    }
}

/// Custom tools from `.tui.toml` `[tools]` — `name = "desc ;; cmd ;; update"`.
fn custom_tools(root: &Path) -> Vec<Tool> {
    let mut out = vec![];
    let mut in_tools = false;
    let Ok(text) = std::fs::read_to_string(root.join(".tui.toml")) else {
        return out;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_tools = line == "[tools]";
            continue;
        }
        if !in_tools {
            continue;
        }
        let Some((name, val)) = line.split_once('=') else {
            continue;
        };
        let val = val.trim().trim_matches('"');
        let parts: Vec<&str> = val.split(";;").map(str::trim).collect();
        out.push(Tool {
            name: name.trim().to_string(),
            desc: parts.first().copied().unwrap_or("").to_string(),
            commands: parts
                .get(1)
                .map(|c| vec![c.to_string()])
                .unwrap_or_default(),
            version: String::new(),
            source: "custom".into(),
            update: parts.get(2).copied().unwrap_or("").to_string(),
            location: String::new(),
        });
    }
    out
}

/// `<cmd> --version` first line, 5s timeout.
fn probe_version(cmd: &str) -> Result<String> {
    let line = run_shell(
        &format!("{cmd} --version"),
        std::time::Duration::from_secs(5),
    )?;
    Ok(line.lines().next().unwrap_or("").trim().to_string())
}

/// Shell command with timeout; returns stdout (or stderr fallback).
fn run_shell(cmd: &str, timeout: std::time::Duration) -> Result<String> {
    #[cfg(windows)]
    let mut child = Command::new("cmd")
        .args(["/c", cmd])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| Error::System(format!("shell: {e}")))?;
    #[cfg(not(windows))]
    let mut child = Command::new("sh")
        .args(["-c", cmd])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| Error::System(format!("shell: {e}")))?;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Ok(None) => {
                let _ = child.kill();
                return Err(Error::System("command timeout".into()));
            }
            Err(e) => return Err(Error::System(e.to_string())),
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|e| Error::System(e.to_string()))?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    if text.trim().is_empty() {
        text = String::from_utf8_lossy(&out.stderr).into_owned();
    }
    Ok(text)
}

impl crate::application::ports::ToolsOps for ToolList {
    fn list(&self) -> Vec<crate::application::ports::ToolRow> {
        self.tools
            .iter()
            .map(|t| {
                (
                    t.name.clone(),
                    t.desc.clone(),
                    t.commands.clone(),
                    t.version.clone(),
                    t.source.clone(),
                    t.update.clone(),
                    t.location.clone(),
                )
            })
            .collect()
    }
    fn status(&self) -> &str {
        &self.status
    }
    fn check_version(&mut self, idx: usize) {
        ToolList::check_version(self, idx);
    }
    fn update(&self, idx: usize) -> Result<String> {
        ToolList::update(self, idx)
    }
    fn run(&self, idx: usize) -> Result<()> {
        ToolList::run(self, idx)
    }
    fn rescan(&mut self, root: &Path) {
        *self = ToolList::load(root);
    }
}
