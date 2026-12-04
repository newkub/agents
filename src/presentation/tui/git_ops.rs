//! Git operations — stage/restore/commit/push/checkout/delete + diff.
//! Stash handlers live in `git_stash.rs`.

use ratatui_ui::toast::ToastLevel;

use super::app::FilesTuiApp;

impl FilesTuiApp {
    /// Refresh per-file git marks for the Files view (abs path → status).
    pub(crate) fn refresh_file_git(&mut self) {
        self.file_git.clear();
        if self.settings.get("files.git_colors", "on") != "on" {
            return;
        }
        self.git_branch.clear();
        self.git_changes = 0;
        if let Ok(report) = self.git.status(self.uc.cwd()) {
            self.git_branch = report.branch.clone();
            self.git_changes = report.entries.len();
            for e in report.entries {
                self.file_git.insert(report.root.join(&e.path), e);
            }
        }
    }

    pub(crate) fn git_toggle_stage(&mut self) {
        let Some(report) = &self.git_report else {
            return;
        };
        let Some(entry) = report.entries.get(self.git_sel) else {
            return;
        };
        let path = entry.path.clone();
        let dir = self.git_dir.clone();
        let staged = entry.is_staged();
        let result = self.git.set_staged(&dir, &path, !staged);
        match result {
            Ok(()) => self.refresh_git(),
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }

    /// Commit staged changes — shared by Commit sub-tab and `c` on Status.
    pub(crate) fn git_commit_text(&mut self, message: &str) {
        if message.trim().is_empty() {
            return;
        }
        let dir = self.git_dir.clone();
        if self.settings.get("git.auto_stage", "off") == "on" {
            let _ = self.git.stage_all(&dir);
        }
        match self.git.commit(&dir, message.trim()) {
            Ok(()) => {
                self.toast("Committed", ToastLevel::Success);
                self.refresh_git();
            }
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }

    /// Diff tab keys — j/k move status selection, a = all-diff toggle.
    pub(crate) fn git_diff_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let len = self.git_report.as_ref().map_or(0, |r| r.entries.len());
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                self.git_sel = (self.git_sel + 1).min(len.saturating_sub(1));
                self.git_diff_follow = false;
                self.refresh_diff();
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.git_sel = self.git_sel.saturating_sub(1);
                self.git_diff_follow = false;
                self.refresh_diff();
            }
            KeyCode::Char('a') => {
                self.git_diff_all = !self.git_diff_all;
                self.refresh_diff();
            }
            KeyCode::Char('f') => {
                self.git_diff_follow = true;
                self.refresh_diff();
            }
            KeyCode::Char('R') => self.refresh_git(),
            _ => {}
        }
    }

    /// Commit sub-tab message input — Enter commits, Esc back to Status.
    pub(crate) fn git_commit_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.input.push(c);
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Enter => {
                let msg = self.input.trim().to_string();
                self.input.clear();
                self.git_commit_text(&msg);
            }
            KeyCode::Char('A') => {
                self.git_commit_amend();
            }
            KeyCode::Esc => {
                self.input.clear();
                self.git_tab = super::app::GitTab::Status;
            }
            KeyCode::Tab | KeyCode::BackTab => self.cycle_git_tab_pub(key.code),
            _ => {}
        }
    }

    /// Tab cycling helper shared by commit input (numbers are top-level now).
    pub(crate) fn cycle_git_tab_pub(&mut self, code: crossterm::event::KeyCode) {
        let dir = if code == crossterm::event::KeyCode::Tab {
            1
        } else {
            -1
        };
        self.cycle_git_tab(dir);
    }

    /// (Re)load diff text for the Diff sub-tab.
    pub(crate) fn refresh_diff(&mut self) {
        let dir = self.git_dir.clone();
        let path = if self.git_diff_all {
            None
        } else if self.git_diff_follow {
            // follow the file selected in the Files panel
            self.preview_target()
                .filter(|e| e.kind == crate::domain::models::FileKind::File)
                .and_then(|e| {
                    e.path
                        .strip_prefix(&dir)
                        .ok()
                        .map(|p| p.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"))
                })
                .or_else(|| {
                    self.git_report
                        .as_ref()
                        .and_then(|r| r.entries.get(self.git_sel))
                        .map(|e| e.path.clone())
                })
        } else {
            self.git_report
                .as_ref()
                .and_then(|r| r.entries.get(self.git_sel))
                .map(|e| e.path.clone())
        };
        self.git_diff = self.git.diff(&dir, path.as_deref()).unwrap_or_default();
    }
}

impl FilesTuiApp {
    /// `A` — amend the last commit keeping its message.
    pub(crate) fn git_commit_amend(&mut self) {
        let dir = self.git_dir.clone();
        match self.git.commit_amend(&dir) {
            Ok(()) => {
                self.toast("Amended", ratatui_ui::toast::ToastLevel::Success);
                self.refresh_git();
            }
            Err(e) => self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error),
        }
    }
}

impl FilesTuiApp {
    /// `r` in Branch — rebase current branch onto the selected branch.
    pub(crate) fn git_rebase_selected(&mut self) {
        let Some((name, _)) = self.git_branches.get(self.git_branch_sel).cloned() else {
            return;
        };
        let dir = self.git_dir.clone();
        match self.git.rebase(&dir, &name) {
            Ok(()) => {
                self.toast("Rebased", ratatui_ui::toast::ToastLevel::Success);
                self.refresh_git();
            }
            Err(e) => self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error),
        }
    }

    /// `c` in Log — cherry-pick the selected commit.
    pub(crate) fn git_cherry_pick_sel(&mut self) {
        let Some(line) = self.git_log.get(self.git_log_sel) else {
            return;
        };
        let rev = line.split_whitespace().next().unwrap_or("").to_string();
        if rev.is_empty() {
            return;
        }
        let dir = self.git_dir.clone();
        match self.git.cherry_pick(&dir, &rev) {
            Ok(()) => {
                self.toast("Cherry-picked", ratatui_ui::toast::ToastLevel::Success);
                self.refresh_git();
            }
            Err(e) => self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error),
        }
    }

    /// `v` in Log — revert the selected commit (first token = hash).
    pub(crate) fn git_revert_sel(&mut self) {
        let Some(line) = self.git_log.get(self.git_log_sel) else {
            return;
        };
        let rev = line.split_whitespace().next().unwrap_or("").to_string();
        if rev.is_empty() {
            return;
        }
        let dir = self.git_dir.clone();
        match self.git.revert(&dir, &rev) {
            Ok(()) => {
                self.toast("Reverted", ratatui_ui::toast::ToastLevel::Success);
                self.refresh_git();
            }
            Err(e) => self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error),
        }
    }
}
