//! Package-manager scanners — `(name, version, update_cmd)` rows.
//! Covers Windows (scoop/winget), macOS/Linux (brew/mise/pipx), and
//! language managers (cargo/npm/bun). Missing tools yield empty vecs.

use std::process::Command;

pub(crate) use super::tools_sources_sys::location_for;
pub use super::tools_sources_sys::{brew, mise, pipx, scoop, winget};

/// One scanned package row.
pub struct Pkg {
    /// Display name.
    pub name: String,
    /// Version string (may be empty).
    pub version: String,
    /// Update command for this package.
    pub update: String,
}

pub(crate) fn sh(bin: &str, args: &[&str]) -> Option<String> {
    Command::new(bin)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// `cargo install --list` → `name vX.Y.Z:`.
pub fn cargo() -> Vec<Pkg> {
    let Some(text) = sh("cargo", &["install", "--list"]) else {
        return vec![];
    };
    text.lines()
        .filter_map(|l| {
            let (name, rest) = l.split_once(' ')?;
            let name = name.trim();
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
            {
                return None;
            }
            let version = rest
                .trim_start_matches('v')
                .split([' ', '('])
                .next()
                .unwrap_or("")
                .to_string();
            Some(Pkg {
                name: name.into(),
                version,
                update: format!("cargo install {name} --force"),
            })
        })
        .collect()
}

/// `npm ls -g --depth=0 --parseable` → package dirs.
pub fn npm() -> Vec<Pkg> {
    let Some(text) = sh("npm", &["ls", "-g", "--depth=0", "--parseable"]) else {
        return vec![];
    };
    text.lines()
        .skip(1)
        .filter_map(|l| {
            let path = l.trim();
            let name = path.rsplit(['/', '\\']).next()?;
            if name.is_empty() || name.starts_with('.') {
                return None;
            }
            // scoped packages: @scope/name → keep both segments
            let parent = path.rsplit(['/', '\\']).nth(1).unwrap_or("");
            let display = if parent.starts_with('@') {
                format!("{parent}/{name}")
            } else {
                name.to_string()
            };
            Some(Pkg {
                name: display.clone(),
                version: String::new(),
                update: format!("npm update -g {display}"),
            })
        })
        .collect()
}

/// `bun pm ls -g` → global bun packages.
pub fn bun() -> Vec<Pkg> {
    let Some(text) = sh("bun", &["pm", "ls", "-g"]) else {
        return vec![];
    };
    text.lines()
        .filter_map(|l| {
            // lines look like: "├── name@1.2.3" or "name@1.2.3"
            let t = l.trim_start_matches(['├', '└', '│', '─', ' ']);
            let (name, ver) = t.split_once('@')?;
            if name.is_empty() {
                return None;
            }
            Some(Pkg {
                name: name.to_string(),
                version: ver.trim().to_string(),
                update: format!("bun update -g {name}"),
            })
        })
        .collect()
}
