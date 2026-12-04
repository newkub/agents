//! Git tab — state, gitui-style sub-tab keys, and git operations.
//! Rendering lives in `git_render.rs`.

use super::app::{FilesTuiApp, GitTab, View};

impl FilesTuiApp {
    /// Switch between the Files and Git tabs; refreshes git on entry.
    pub(crate) fn toggle_view(&mut self) {
        self.view = match self.view {
            View::Git => View::Files,
            _ => View::Git,
        };
        if self.view == View::Git {
            self.refresh_git();
        }
    }

    /// Reload the git status snapshot for the current directory.
    pub(crate) fn refresh_git(&mut self) {
        match self.git.status(self.uc.cwd()) {
            Ok(report) => {
                self.git_dir = report.root.clone();
                let n = report.entries.len();
                self.git_report = Some(report);
                self.git_error.clear();
                if self.git_sel >= n {
                    self.git_sel = n.saturating_sub(1);
                }
            }
            Err(e) => {
                self.git_error = e.to_string();
                self.git_report = None;
                self.git_dir = self.uc.cwd().to_path_buf();
            }
        }
        self.refresh_branches();
        self.refresh_log();
        self.git_tags = self.git.tags(&self.git_dir).unwrap_or_default();
    }

    fn refresh_branches(&mut self) {
        self.git_branches = self.git.branches(&self.git_dir).unwrap_or_default();
        if self.git_branch_sel >= self.git_branches.len() {
            self.git_branch_sel = self.git_branches.len().saturating_sub(1);
        }
    }

    fn refresh_log(&mut self) {
        self.git_log = self.git.log(&self.git_dir, 30).unwrap_or_default();
        if self.git_log_sel >= self.git_log.len() {
            self.git_log_sel = self.git_log.len().saturating_sub(1);
        }
    }

    /// Key handling while the Git tab is active (Normal mode only).
    pub(crate) fn git_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        // Sub-tab switching: 1-4 or [ ].
        match key.code {
            KeyCode::Tab => {
                self.cycle_git_tab(1);
                return;
            }
            KeyCode::BackTab => {
                self.cycle_git_tab(-1);
                return;
            }
            KeyCode::Char('t') | KeyCode::Esc if !self.git_branch_new && !self.git_stash_new => {
                self.toggle_view();
                return;
            }
            _ => {}
        }
        if self.git_branch_new {
            self.git_branch_new_key(key);
            return;
        }
        if self.git_stash_new {
            self.git_stash_new_key(key);
            return;
        }
        match key.code {
            crossterm::event::KeyCode::Left => {
                self.git_focus = self.git_focus.saturating_sub(1);
                return;
            }
            crossterm::event::KeyCode::Right => {
                self.git_focus = (self.git_focus + 1).min(2);
                return;
            }
            _ => {}
        }
        // Left column = sub-tab list; right column = read-only info.
        if self.git_focus == 0 {
            match key.code {
                crossterm::event::KeyCode::Up => self.cycle_git_tab(-1),
                crossterm::event::KeyCode::Down => self.cycle_git_tab(1),
                crossterm::event::KeyCode::Char(c @ '1'..='6') => {
                    self.git_tab = GitTab::ALL[(c as usize - '1' as usize) % 6];
                    self.on_git_tab_enter();
                }
                crossterm::event::KeyCode::Enter => self.git_focus = 1,
                _ => {}
            }
            return;
        }
        if self.git_focus == 2 {
            return;
        }
        match self.git_tab {
            GitTab::Status => self.git_status_key(key),
            GitTab::Commit => self.git_commit_key(key),
            GitTab::Branch if self.git_tag_new => self.git_tag_key(key),
            GitTab::Branch => self.git_branch_key(key),
            GitTab::Log => self.git_log_key(key),
            GitTab::Diff => self.git_diff_key(key),
            GitTab::Stash => self.git_stash_key(key),
        }
    }

    /// Cycle git sub-tabs forward/back with Tab/BackTab.
    pub(crate) fn cycle_git_tab(&mut self, dir: i32) {
        const ORDER: &[GitTab] = &[
            GitTab::Status,
            GitTab::Commit,
            GitTab::Branch,
            GitTab::Log,
            GitTab::Diff,
            GitTab::Stash,
        ];
        let cur = ORDER.iter().position(|t| *t == self.git_tab).unwrap_or(0) as i32;
        let next = (cur + dir).rem_euclid(ORDER.len() as i32) as usize;
        self.git_tab = ORDER[next];
        self.on_git_tab_enter();
    }

    /// Load per-tab data when entering a sub-tab.
    pub(crate) fn on_git_tab_enter(&mut self) {
        match self.git_tab {
            GitTab::Diff => self.refresh_diff(),
            GitTab::Stash => self.refresh_stash(),
            _ => {}
        }
    }
}
