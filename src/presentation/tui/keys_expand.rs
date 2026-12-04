//! Key helpers — directory expand/collapse for the accordion tree.
//! Split from `keys_files.rs`.

use super::app::FilesTuiApp;

impl FilesTuiApp {
    /// Selected entry is a directory.
    pub(crate) fn selected_is_dir(&self) -> bool {
        self.uc
            .selected_entry()
            .map(|e| e.kind == crate::domain::models::FileKind::Dir)
            .unwrap_or(false)
    }

    /// Expand the selected dir node inline (accordion tree).
    pub(crate) fn expand_selected_dir(&mut self) {
        let Some(path) = self.uc.selected_entry().map(|e| e.path.clone()) else {
            return;
        };
        if !self.tree.is_expanded(&path) {
            self.tree.toggle(&path);
        }
        self.refresh_tree_rows();
        if let Some(i) = self.tree_rows.iter().position(|r| r.path == path) {
            self.tree_sel = i;
        }
    }

    /// Collapse the selected dir node; returns true when something collapsed.
    pub(crate) fn collapse_selected_dir(&mut self) -> bool {
        let Some(path) = self.uc.selected_entry().map(|e| e.path.clone()) else {
            return false;
        };
        if !self.tree.is_expanded(&path) {
            return false;
        }
        self.tree.toggle(&path);
        self.refresh_tree_rows();
        true
    }

    /// `E` — expand every dir in the current listing one level.
    pub(crate) fn expand_level(&mut self) {
        self.accordion = true;
        for e in self.uc.entries() {
            if e.kind == crate::domain::models::FileKind::Dir && !self.tree.is_expanded(&e.path) {
                self.tree.toggle(&e.path);
            }
        }
        self.refresh_tree_rows();
    }
}
