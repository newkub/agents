//! Central store location — single source for the `.tui/` state dir.
//! Config override: `TUI_DIR` env var or `[store] dir` in `.tui.toml`.

use std::path::{Path, PathBuf};

/// Resolve the state dir for `root`: env `TUI_DIR` > `.tui.toml [store] dir`
/// > default `.tui`.
pub fn tui_dir(root: &Path) -> PathBuf {
    if let Ok(d) = std::env::var("TUI_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(d);
        }
    }
    let toml = root.join(".tui.toml");
    if let Ok(text) = std::fs::read_to_string(&toml) {
        for line in text.lines() {
            let t = line.trim();
            if let Some(v) = t.strip_prefix("dir") {
                if let Some(val) = v.trim_start().strip_prefix('=') {
                    let val = val.trim().trim_matches('"').trim_matches('\'');
                    if !val.is_empty() && !val.starts_with('[') {
                        return root.join(val);
                    }
                }
            }
        }
    }
    root.join(".tui")
}
