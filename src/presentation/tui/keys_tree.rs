//! Key handlers — split per focus area to respect the 250-line rule.

use crossterm::event::{KeyCode, KeyEvent};

use super::app::{FilesTuiApp, Focus, Mode};

impl FilesTuiApp {
    pub(crate) fn tree_key(&mut self, key: KeyEvent) {
        self.refresh_tree_rows();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                self.tree_sel = (self.tree_sel + 1).min(self.tree_rows.len().saturating_sub(1));
            }
            KeyCode::Char('k') | KeyCode::Up => self.tree_sel = self.tree_sel.saturating_sub(1),
            KeyCode::Char('g') => self.tree_sel = 0,
            KeyCode::Char('G') => {
                self.tree_sel = self.tree_rows.len().saturating_sub(1);
            }
            KeyCode::Char('h') | KeyCode::Left => self.tree_collapse_or_parent(),
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter => {
                self.tree_jump_dir();
            }
            KeyCode::Tab => {
                self.tree_tab = (self.tree_tab + 1) % 2;
                self.tree_sel = 0;
            }
            KeyCode::Char('m') => self.tree_toggle_pin_dir(),
            KeyCode::Char('p') => self.focus = Focus::List,
            KeyCode::Char('n') => self.focus = Focus::Preview,
            KeyCode::Char('P') => {
                self.pin_mode = (self.pin_mode + 1) % 3;
                self.tree_pinned = self.pin_mode > 0;
            }
            _ => {}
        }
    }
}

impl FilesTuiApp {
    /// Jump to the dir at `tree_sel` in the pin/recent tab.
    pub(crate) fn tree_jump_dir(&mut self) {
        let dir = if self.tree_tab == 0 {
            self.pinned_dirs.get(self.tree_sel).cloned()
        } else {
            self.recent_dirs.get(self.tree_sel).cloned()
        };
        if let Some(d) = dir {
            if d.is_dir() {
                if let Err(e) = self.uc.navigate_to(&d) {
                    self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error);
                } else {
                    self.after_nav();
                }
            } else if let Some(parent) = d.parent() {
                // pinned file — jump to its folder and select it
                if let Err(e) = self.uc.navigate_to(parent) {
                    self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error);
                    return;
                }
                self.after_nav();
                let name = d.file_name().map(|n| n.to_string_lossy().into_owned());
                if let Some(name) = name {
                    if let Some(i) = self.uc.entries().iter().position(|en| en.name == name) {
                        self.uc.select_index(i);
                    }
                }
                self.after_nav_soft();
            }
        }
    }

    /// `m` — pin/unpin the current dir in the 📌 tab.
    pub(crate) fn tree_toggle_pin_dir(&mut self) {
        let cwd = self.uc.cwd().to_path_buf();
        if let Some(i) = self.pinned_dirs.iter().position(|p| *p == cwd) {
            self.pinned_dirs.remove(i);
        } else {
            self.pinned_dirs.insert(0, cwd);
        }
        self.persist_places();
    }
}

impl FilesTuiApp {
    /// `v` — toggle the bulk-select mark on the selected entry.
    pub(crate) fn toggle_mark(&mut self) {
        let Some(entry) = self.uc.selected_entry() else {
            return;
        };
        if !self.marked.remove(&entry.path) {
            self.marked.insert(entry.path.clone());
        }
        self.toast(
            format!("{} marked", self.marked.len()),
            ratatui_ui::toast::ToastLevel::Info,
        );
    }

    /// Accordion mode — j/k move tree_sel, l expands/enters, h collapses,
    /// Enter opens dir or selects file. Mirrors ranger/nnn semantics.
    pub(crate) fn accordion_key(&mut self, key: KeyEvent) {
        use crossterm::event::KeyCode;
        self.refresh_tree_rows();
        let len = self.tree_rows.len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                self.tree_sel = (self.tree_sel + 1).min(len.saturating_sub(1));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.tree_sel = self.tree_sel.saturating_sub(1);
            }
            KeyCode::Char('g') => self.tree_sel = 0,
            KeyCode::Char('G') => self.tree_sel = len.saturating_sub(1),
            KeyCode::PageDown => {
                let page = self.page.max(1).min(len);
                self.tree_sel = (self.tree_sel + page).min(len.saturating_sub(1));
            }
            KeyCode::PageUp => {
                let page = self.page.max(1).min(len);
                self.tree_sel = self.tree_sel.saturating_sub(page);
            }
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter => {
                self.accordion_enter();
            }
            KeyCode::Char('h') | KeyCode::Left => {
                if !self.accordion_collapse() {
                    self.nav_parent();
                }
            }
            KeyCode::Char('e') => self.accordion = false,
            KeyCode::Char('~') => {
                if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
                    if let Err(e) = self.uc.navigate_to(std::path::PathBuf::from(home)) {
                        self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error);
                    } else {
                        self.after_nav();
                    }
                }
            }
            _ => self.list_key_flat_fallback(key),
        }
    }

    /// Enter/Right on the selected tree row.
    fn accordion_enter(&mut self) {
        let Some(row) = self.tree_rows.get(self.tree_sel).cloned() else {
            return;
        };
        if row.path.is_dir() {
            if self.tree.is_expanded(&row.path) {
                // already open — step inside
                if let Err(e) = self.uc.navigate_to(&row.path) {
                    self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error);
                } else {
                    self.after_nav();
                }
            } else {
                self.tree.toggle(&row.path);
                self.refresh_tree_rows();
            }
        } else {
            // file — jump to parent and select it
            if let Some(parent) = row.path.parent() {
                if let Err(e) = self.uc.navigate_to(parent) {
                    self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error);
                    return;
                }
                self.after_nav();
                let name = row
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned());
                if let Some(name) = name {
                    if let Some(i) = self.uc.entries().iter().position(|en| en.name == name) {
                        self.uc.select_index(i);
                    }
                }
                self.after_nav_soft();
            }
        }
    }

    /// Collapse the selected dir node; true when something collapsed.
    fn accordion_collapse(&mut self) -> bool {
        let Some(row) = self.tree_rows.get(self.tree_sel) else {
            return false;
        };
        let path = row.path.clone();
        if !self.tree.is_expanded(&path) {
            return false;
        }
        self.tree.toggle(&path);
        self.refresh_tree_rows();
        true
    }

    /// Keys not handled by accordion nav fall back to flat-list actions.
    fn list_key_flat_fallback(&mut self, key: KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Char('v') => self.toggle_mark(),
            KeyCode::Char('V') => {
                self.marked.clear();
                self.batch_delete.clear();
            }
            KeyCode::Char('d') => {
                if !self.marked.is_empty() {
                    self.batch_delete = self.marked.iter().cloned().collect();
                    self.mode = Mode::ConfirmDelete;
                } else if self.settings.get("files.confirm_delete", "on") == "on" {
                    self.mode = Mode::ConfirmDelete;
                } else {
                    let _ = self.uc.delete_selected();
                    self.reload();
                }
            }
            KeyCode::Char('R') => {
                if !self.marked.is_empty() {
                    self.mode = Mode::BatchRename;
                    self.input.clear();
                } else {
                    self.reload();
                }
            }
            KeyCode::Char('/') => {
                self.mode = Mode::Filter;
                self.input = self.uc.filter().to_string();
            }
            _ => {}
        }
    }
}
