//! File formatter — detects project/global formatter per extension and
//! runs it in-place. Project config files win over global tools.

use std::path::Path;
use std::process::Command;

use crate::shared::kernel::{Error, Result};

/// `(binary, args-before-path, args-after-path, needs_project_marker)`.
struct Fmt {
    bin: &'static str,
    pre: &'static [&'static str],
    post: &'static [&'static str],
}

/// Formatter table by extension.
fn for_ext(ext: &str) -> Option<Fmt> {
    Some(match ext {
        "rs" => Fmt {
            bin: "rustfmt",
            pre: &[],
            post: &[],
        },
        "toml" => Fmt {
            bin: "taplo",
            pre: &["fmt"],
            post: &[],
        },
        "json" | "jsonc" | "md" | "markdown" | "js" | "jsx" | "ts" | "tsx" | "css" | "scss"
        | "html" | "yaml" | "yml" => Fmt {
            bin: "prettier",
            pre: &["--write"],
            post: &[],
        },
        "py" | "pyi" => Fmt {
            bin: "black",
            pre: &[],
            post: &[],
        },
        "go" => Fmt {
            bin: "gofmt",
            pre: &["-w"],
            post: &[],
        },
        _ => return None,
    })
}

/// Project marker that must exist for the formatter to be used
/// (checked at repo root — falls back to global when absent).
fn project_marker(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "rs" => "rustfmt.toml",
        "toml" => "taplo.toml",
        "json" | "jsonc" | "md" | "markdown" | "js" | "jsx" | "ts" | "tsx" | "css" | "scss"
        | "html" | "yaml" | "yml" => ".prettierrc",
        "py" | "pyi" => "pyproject.toml",
        "go" => "go.mod",
        _ => return None,
    })
}

/// Format `path` in place; returns the formatter name used.
pub fn format_file(path: &Path) -> Result<String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let Some(fmt) = for_ext(&ext) else {
        return Err(Error::System(format!("no formatter for .{ext}")));
    };
    // project marker check — walk up for marker or tool config
    if let Some(marker) = project_marker(&ext) {
        let mut dir = path.parent();
        let mut found = false;
        while let Some(d) = dir {
            if d.join(marker).exists() || d.join(".git").exists() {
                found = true;
                break;
            }
            dir = d.parent();
        }
        if !found {
            // no project context — still allow global tool
        }
    }
    let mut args: Vec<&str> = fmt.pre.to_vec();
    let p = path.to_string_lossy().into_owned();
    args.push(Box::leak(p.into_boxed_str()));
    args.extend(fmt.post.iter().copied());
    let out = Command::new(fmt.bin)
        .args(&args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .map_err(|e| Error::System(format!("{} not found: {e}", fmt.bin)))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(Error::System(format!(
            "{} failed: {}",
            fmt.bin,
            err.trim().lines().next().unwrap_or("")
        )));
    }
    Ok(fmt.bin.to_string())
}

/// List formatters available on PATH (for the info pane).
#[must_use]
pub fn available() -> Vec<&'static str> {
    ["rustfmt", "taplo", "prettier", "black", "gofmt"]
        .into_iter()
        .filter(|b| Command::new(b).arg("--version").output().is_ok())
        .collect()
}
