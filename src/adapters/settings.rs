//! Settings store — `.tui/tui.db` `settings` table (legacy
//! `.tui/settings.json` kept as fallback/import source).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::sqlite::SqliteDb;

/// Settings key→value store.
#[derive(Debug, Default)]
pub struct Settings {
    map: BTreeMap<String, String>,
    path: PathBuf,
    db: Option<SqliteDb>,
}

/// Known setting keys with allowed values.
pub const OPTIONS: &[(&str, &str, &[&str])] = &[
    (
        "files.show_hidden",
        "Show hidden files by default",
        &["off", "on"],
    ),
    (
        "files.confirm_delete",
        "Confirm before delete",
        &["off", "on"],
    ),
    (
        "files.sort_by",
        "Default sort",
        &["name", "size", "modified", "kind"],
    ),
    ("files.sort_order", "Sort order", &["asc", "desc"]),
    ("ui.icons", "Icon set", &["nerd", "mdi", "ascii", "none"]),
    ("preview.wrap", "Wrap long lines", &["off", "on"]),
    ("preview.line_numbers", "Line numbers", &["off", "on"]),
    ("ui.mouse", "Mouse capture", &["off", "on"]),
    ("files.git_colors", "Git colors in files", &["off", "on"]),
    ("preview.syntax", "Syntax highlight", &["off", "on"]),
    ("ui.tab_bar", "Tab bar", &["off", "on"]),
    ("ui.footer", "Footer hints", &["off", "on"]),
    (
        "git.auto_stage",
        "Stage on paste? (reserved)",
        &["off", "on"],
    ),
    ("lsp.enabled", "LSP diagnostics", &["off", "on"]),
    (
        "agents.autostart",
        "Auto-create agent session",
        &["off", "on"],
    ),
    ("agents.acp", "ZeroClaw ACP protocol", &["off", "on"]),
];

impl Settings {
    /// Load settings from `<root>/.tui/tui.db` (legacy `settings.json`
    /// imported on first run; missing = defaults).
    #[must_use]
    pub fn load(root: &Path) -> Self {
        let dir = crate::application::paths::tui_dir(root);
        let path = dir.join("settings.json");
        let db = SqliteDb::open(&dir);
        let mut map = db
            .as_ref()
            .and_then(|d| d.settings_all().ok())
            .unwrap_or_default();
        if map.is_empty() {
            map = read_json(&path);
            // One-time migration: import legacy JSON into sqlite.
            if let Some(d) = &db {
                if !map.is_empty() {
                    let _ = d.settings_replace_all(&map);
                }
            }
        }
        Self { map, path, db }
    }

    /// Get a value (default `d`).
    #[must_use]
    pub fn get(&self, key: &str, default: &str) -> String {
        self.map.get(key).cloned().unwrap_or_else(|| default.into())
    }

    /// Set + persist.
    pub fn set(&mut self, key: &str, value: &str) {
        let Ok(key) = crate::application::validate::setting_key(key) else {
            return;
        };
        self.map.insert(key, value.into());
        self.save();
    }

    /// Cycle a bool-ish option.
    pub fn toggle(&mut self, key: &str) {
        let cur = self.get(key, "off");
        self.set(key, if cur == "on" { "off" } else { "on" });
    }

    /// All options with current values.
    #[must_use]
    pub fn rows(&self) -> Vec<(String, String, String)> {
        OPTIONS
            .iter()
            .map(|(k, label, _)| (k.to_string(), label.to_string(), self.get(k, "off")))
            .collect()
    }

    fn save(&self) {
        if let Some(db) = &self.db {
            let _ = db.settings_replace_all(&self.map);
            return;
        }
        if let Some(p) = self.path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let mut o = Map::new();
        for (k, v) in &self.map {
            o.insert(k.clone(), Value::String(v.clone()));
        }
        let _ = std::fs::write(&self.path, Value::Object(o).to_string());
    }
}

/// Read the legacy `settings.json` (object of string values).
fn read_json(path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Ok(text) = std::fs::read_to_string(path) {
        if let Ok(Value::Object(o)) = serde_json::from_str::<Value>(&text) {
            for (k, val) in o {
                if let Some(s) = val.as_str() {
                    map.insert(k, s.to_string());
                }
            }
        }
    }
    map
}

impl crate::application::ports::SettingsOps for Settings {
    fn rows(&self) -> Vec<(String, String, String)> {
        Settings::rows(self)
    }
    fn get(&self, key: &str, default: &str) -> String {
        Settings::get(self, key, default)
    }
    fn set(&mut self, key: &str, value: &str) {
        Settings::set(self, key, value);
    }
}
