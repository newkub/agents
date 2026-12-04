//! Key handling — focus cycling, tree collapse, post-navigation state.
//! Split from `keys.rs`.

use ratatui_ui::toast::ToastLevel;

use super::app::{FilesTuiApp, Focus};

impl FilesTuiApp {
    /// Arrow-key panel hop — Left/Right cycle the Files focus order
    /// (list → tree → preview → inspector), wrapping at the edges.
    pub(crate) fn focus_arrow(&mut self, dir: i32) {
        let order = [Focus::List, Focus::Tree, Focus::Preview, Focus::Inspector];
        let pos = order.iter().position(|f| *f == self.focus).unwrap_or(0) as i32;
        self.focus = order[(pos + dir).rem_euclid(order.len() as i32) as usize];
    }

    pub(crate) fn cycle_focus(&mut self, reverse: bool) {
        let order = [Focus::List, Focus::Tree, Focus::Preview, Focus::Inspector];
        let pos = order.iter().position(|f| *f == self.focus).unwrap_or(0);
        let next = if reverse {
            (pos + order.len() - 1) % order.len()
        } else {
            (pos + 1) % order.len()
        };
        self.focus = order[next];
    }

    pub(crate) fn tree_collapse_or_parent(&mut self) {
        self.refresh_tree_rows();
        let Some(row) = self.tree_rows.get(self.tree_sel) else {
            return;
        };
        let path = row.path.clone();
        if self.tree.is_expanded(&path) {
            self.tree.toggle(&path);
        } else if let Err(e) = self.uc.navigate_up() {
            self.toast(e.to_string(), ToastLevel::Error);
        } else {
            self.after_nav();
        }
    }

    /// Recompute flattened tree rows (cheap; children are cached).
    pub(crate) fn refresh_tree_rows(&mut self) {
        let show_hidden = self.uc.show_hidden();
        self.tree_rows = self
            .tree
            .rows(&self.tree_root, show_hidden)
            .unwrap_or_default();
        if self.tree_sel >= self.tree_rows.len() {
            self.tree_sel = self.tree_rows.len().saturating_sub(1);
        }
    }

    pub(crate) fn note_recent_dir(&mut self) {
        let cwd = self.uc.cwd().to_path_buf();
        self.recent_dirs.retain(|p| *p != cwd);
        self.recent_dirs.insert(0, cwd);
        self.recent_dirs.truncate(30);
        self.persist_places();
    }

    /// Persist Places pin/recent lists into the settings store.
    pub(crate) fn persist_places(&mut self) {
        let enc = |v: &[std::path::PathBuf]| {
            serde_json::to_string(
                &v.iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>(),
            )
            .unwrap_or_default()
        };
        self.settings.set("places.pinned", &enc(&self.pinned_dirs));
        self.settings.set("places.recent", &enc(&self.recent_dirs));
    }

    pub(crate) fn after_nav(&mut self) {
        self.note_recent_dir();
        self.sync_tree();
        self.list_scroll = 0;
        self.preview_scroll = 0;
        self.preview = None;
        self.preview_path = None;
        self.code_text = None;
        self.refresh_tree_rows();
        self.refresh_file_git();
    }

    pub(crate) fn after_nav_soft(&mut self) {
        self.note_recent_dir();
        self.sync_tree();
        self.preview = None;
        self.preview_path = None;
        self.code_text = None;
        self.refresh_tree_rows();
    }
}
