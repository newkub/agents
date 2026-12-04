//! Package-manager scanners — Windows (scoop/winget) and
//! Unix (mise/brew/pipx) sources. Split from `tools_sources.rs`.

use super::tools_sources::{sh, Pkg};

/// `scoop list` (Windows) → `Name Version Source` columns.
pub fn scoop() -> Vec<Pkg> {
    let Some(text) = sh("scoop", &["list"]) else {
        return vec![];
    };
    text.lines()
        .skip(1) // header
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let name = it.next()?;
            let version = it.next().unwrap_or("").to_string();
            Some(Pkg {
                name: name.into(),
                version,
                update: format!("scoop update {name}"),
            })
        })
        .collect()
}

/// `winget list` (Windows) → table rows `Name Id Version Source`.
pub fn winget() -> Vec<Pkg> {
    let Some(text) = sh(
        "winget",
        &[
            "list",
            "--accept-source-agreements",
            "--disable-interactivity",
        ],
    ) else {
        return vec![];
    };
    let mut out = vec![];
    let mut in_table = false;
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('-') {
            in_table = true;
            continue;
        }
        if !in_table || t.is_empty() {
            continue;
        }
        let cols: Vec<&str> = t.split_whitespace().collect();
        // name may contain spaces — take first col as name, version = 3rd-from-end-ish
        if cols.len() >= 3 {
            let name = cols[0].to_string();
            let version = cols
                .get(cols.len().saturating_sub(2))
                .unwrap_or(&"")
                .to_string();
            out.push(Pkg {
                name,
                version,
                update: "winget upgrade".into(), // per-id upgrade needs the Id column
            });
        }
    }
    out
}

/// `mise ls` → `tool version` lines.
pub fn mise() -> Vec<Pkg> {
    let Some(text) = sh("mise", &["ls"]) else {
        return vec![];
    };
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let name = it.next()?;
            let version = it.next().unwrap_or("").trim_start_matches('v').to_string();
            if name.contains('@') {
                return None; // skip "tool@version" request lines
            }
            Some(Pkg {
                name: name.into(),
                version,
                update: format!("mise upgrade {name}"),
            })
        })
        .collect()
}

/// `brew leaves` + `brew list --versions` (macOS/Linux).
pub fn brew() -> Vec<Pkg> {
    let (Some(names), Some(vers)) = (sh("brew", &["leaves"]), sh("brew", &["list", "--versions"]))
    else {
        return vec![];
    };
    let vmap: std::collections::HashMap<String, String> = vers
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            Some((it.next()?.to_string(), it.next().unwrap_or("").to_string()))
        })
        .collect();
    names
        .lines()
        .filter_map(|n| {
            let name = n.trim();
            if name.is_empty() {
                return None;
            }
            Some(Pkg {
                name: name.into(),
                version: vmap.get(name).cloned().unwrap_or_default(),
                update: format!("brew upgrade {name}"),
            })
        })
        .collect()
}

/// `pipx list --short` → `pkg vX.Y.Z`.
pub fn pipx() -> Vec<Pkg> {
    let Some(text) = sh("pipx", &["list", "--short"]) else {
        return vec![];
    };
    text.lines()
        .filter_map(|l| {
            let (name, ver) = l.trim().split_once(' ')?;
            Some(Pkg {
                name: name.trim_end_matches(".py").into(),
                version: ver.trim().trim_start_matches('v').to_string(),
                update: format!("pipx upgrade {name}"),
            })
        })
        .collect()
}

/// Best-guess install location per package manager.
pub(crate) fn location_for(source: &str, name: &str) -> String {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default();
    match source {
        "cargo" => format!("{home}/.cargo/bin/{name}"),
        "scoop" => format!("{home}/scoop/shims/{name}"),
        "pipx" => format!("{home}/.local/bin/{name}"),
        "mise" => format!("{home}/.local/share/mise/installs"),
        "npm" | "bun" => "global node_modules".into(),
        "winget" => "WinGet Links".into(),
        "brew" => "/opt/homebrew/bin".into(),
        _ => "custom (.tui.toml)".into(),
    }
}
