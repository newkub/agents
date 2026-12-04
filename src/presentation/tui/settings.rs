//! Settings tab — Per-App / Global groups, two-panel focus (Tab).
//! Persisted to `.tui/settings.json`.

use super::app::{FilesTuiApp, View};

/// Sidebar entry: `(group, name, kind)` — kind: options cat / info / debug.
/// Kinds 0-4 are option cats (aligned with `CATS`), 5 shortcuts, 6 data,
/// 7 debug toggle, 8-10 per-app info (GitHub/Notes/Tools), 11 help+usage,
/// 12 raw config dump, 13 live info (replaces the old footer).
pub(crate) const SIDEBAR: &[(&str, &str, u8)] = &[
    ("Per-App", "Files", 0),
    ("Per-App", "UI", 1),
    ("Per-App", "Git", 2),
    ("Per-App", "LSP", 3),
    ("Per-App", "Agents", 4),
    ("Per-App", "GitHub", 8),
    ("Per-App", "Notes", 9),
    ("Per-App", "Tools", 10),
    ("Global", "Shortcuts", 5),
    ("Global", "Data & Paths", 6),
    ("Global", "Help & Usage", 11),
    ("Global", "Config", 12),
    ("Global", "Info", 13),
    ("Global", "Debug", 7),
];

/// Per-app category → option keys.
const CATS: &[(&str, &[&str])] = &[
    (
        "Files",
        &[
            "files.show_hidden",
            "files.confirm_delete",
            "files.sort_by",
            "files.sort_order",
            "files.git_colors",
        ],
    ),
    (
        "UI",
        &[
            "ui.icons",
            "preview.wrap",
            "preview.line_numbers",
            "preview.syntax",
            "ui.mouse",
            "ui.tab_bar",
            "ui.footer",
        ],
    ),
    ("Git", &["git.auto_stage"]),
    ("LSP", &["lsp.enabled"]),
    ("Agents", &["agents.autostart", "agents.acp"]),
];

/// Current sidebar index → (group header changed?, name, kind).
pub(crate) fn cat_keys(idx: usize) -> &'static [&'static str] {
    CATS.get(idx).map(|c| c.1).unwrap_or(&[])
}

impl FilesTuiApp {
    /// Settings keys — Tab switches panel focus; j/k move; h/l edit.
    pub(crate) fn settings_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        if self.setting_search {
            self.setting_search_key(key);
            return;
        }
        let idx = self.setting_cat.min(SIDEBAR.len() - 1);
        let kind = SIDEBAR[idx].2;
        match key.code {
            KeyCode::Char('/') => {
                self.setting_search = true;
                self.setting_search_sel = 0;
                self.input.clear();
            }
            KeyCode::Tab => self.setting_focus = 1 - self.setting_focus,
            KeyCode::BackTab => self.setting_focus = 1 - self.setting_focus,
            KeyCode::Char('j') | KeyCode::Down => {
                if self.setting_focus == 0 {
                    self.setting_cat = (idx + 1).min(SIDEBAR.len() - 1);
                    self.setting_sel = 0;
                } else {
                    self.setting_sel =
                        (self.setting_sel + 1).min(cat_keys(idx).len().saturating_sub(1));
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.setting_focus == 0 {
                    self.setting_cat = idx.saturating_sub(1);
                    self.setting_sel = 0;
                } else {
                    self.setting_sel = self.setting_sel.saturating_sub(1);
                }
            }
            KeyCode::Char('h') => {
                if self.setting_focus == 1 {
                    self.setting_cycle(-1);
                }
            }
            KeyCode::Left => self.setting_focus = 0,
            KeyCode::Right => self.setting_focus = 1,
            KeyCode::Char('r') if self.setting_focus == 1 => self.setting_reset(),
            KeyCode::Char('l') | KeyCode::Char(' ') | KeyCode::Enter => {
                if self.setting_focus == 1 {
                    if kind == 7 {
                        {
                            let v = self.settings.get("debug.enabled", "off");
                            self.settings
                                .set("debug.enabled", if v == "on" { "off" } else { "on" });
                        }
                    } else {
                        self.setting_cycle(1);
                    }
                } else if kind == 7 {
                    {
                        let v = self.settings.get("debug.enabled", "off");
                        self.settings
                            .set("debug.enabled", if v == "on" { "off" } else { "on" });
                    }
                }
            }
            KeyCode::Char('t') | KeyCode::Esc => self.view = View::Files,
            _ => {}
        }
    }

    /// Cycle the selected option's value (per-app cats + debug row).
    fn setting_cycle(&mut self, dir: i32) {
        let idx = self.setting_cat.min(SIDEBAR.len() - 1);
        let keys = cat_keys(idx);
        let kind = SIDEBAR[idx.min(SIDEBAR.len() - 1)].2;
        let key = if kind == 7 {
            Some("debug.enabled")
        } else {
            keys.get(self.setting_sel).copied()
        };
        let Some(key) = key else { return };
        if let Some((_, _, allowed)) = crate::adapters::settings::OPTIONS
            .iter()
            .find(|(k, _, _)| *k == key)
        {
            let cur = self.settings.get(key, allowed[0]);
            let pos = allowed.iter().position(|v| *v == cur).unwrap_or(0) as i32;
            let next = (pos + dir).rem_euclid(allowed.len() as i32) as usize;
            self.settings.set(key, allowed[next]);
        }
    }

    /// `r` — reset the selected option to its default (first allowed value).
    fn setting_reset(&mut self) {
        let idx = self.setting_cat.min(SIDEBAR.len() - 1);
        let keys = cat_keys(idx);
        let Some(key) = keys.get(self.setting_sel).copied() else {
            return;
        };
        if let Some((_, _, allowed)) = crate::adapters::settings::OPTIONS
            .iter()
            .find(|(k, _, _)| *k == key)
        {
            self.settings.set(key, allowed[0]);
        }
    }
}
