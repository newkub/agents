//! Git tab — per-sub-tab key handlers. Split from `git.rs`.

use ratatui_ui::toast::ToastLevel;

use super::app::{FilesTuiApp, GitTab};

impl FilesTuiApp {
    pub(crate) fn git_status_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let len = self.git_report.as_ref().map_or(0, |r| r.entries.len());
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                let next = (self.git_sel + 1).min(len.saturating_sub(1));
                if next == self.git_sel && len > 0 {
                    self.git_focus = 2;
                } else {
                    self.git_sel = next;
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.git_sel == 0 {
                    self.git_focus = 0;
                } else {
                    self.git_sel -= 1;
                }
            }
            KeyCode::Char('g') => self.git_sel = 0,
            KeyCode::Char('G') => self.git_sel = len.saturating_sub(1),
            KeyCode::Char(' ') => self.git_toggle_stage(),
            KeyCode::Char('c') => self.git_tab = GitTab::Commit,
            KeyCode::Char('d') => self.git_tab = GitTab::Diff,
            KeyCode::Char('r') => self.git_restore_selected(),
            KeyCode::Char('f') => self.git_fetch(),
            KeyCode::Char('F') => self.git_pull(),
            KeyCode::Char('P') => self.git_push(),
            KeyCode::Char('R') => self.refresh_git(),
            _ => {}
        }
    }

    pub(crate) fn git_branch_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let len = self.git_branches.len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                let next = (self.git_branch_sel + 1).min(len.saturating_sub(1));
                if next == self.git_branch_sel && len > 0 {
                    self.git_focus = 2;
                } else {
                    self.git_branch_sel = next;
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.git_branch_sel == 0 {
                    self.git_focus = 0;
                } else {
                    self.git_branch_sel -= 1;
                }
            }
            KeyCode::Char('g') => self.git_branch_sel = 0,
            KeyCode::Char('G') => self.git_branch_sel = len.saturating_sub(1),
            KeyCode::Enter => self.git_checkout_selected(),
            KeyCode::Char('n') => {
                self.git_branch_new = true;
                self.input.clear();
            }
            KeyCode::Char('d') => self.git_delete_branch_selected(),
            KeyCode::Char('t') => {
                self.git_tag_new = true;
                self.input.clear();
            }
            KeyCode::Char('r') => self.git_rebase_selected(),
            KeyCode::Char('R') => self.refresh_git(),
            _ => {}
        }
    }

    /// Tag-name input (`t` in Branch tab).
    pub(crate) fn git_tag_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => {
                self.git_tag_new = false;
                self.input.clear();
            }
            KeyCode::Enter => {
                let name = self.input.trim().to_string();
                self.input.clear();
                self.git_tag_new = false;
                if !name.is_empty() {
                    let dir = self.git_dir.clone();
                    match self.git.tag_create(&dir, &name) {
                        Ok(()) => {
                            self.toast("Tagged", ratatui_ui::toast::ToastLevel::Success);
                            self.refresh_git();
                        }
                        Err(e) => self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error),
                    }
                }
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.input.push(c);
            }
            _ => {}
        }
    }

    pub(crate) fn git_branch_new_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => {
                self.git_branch_new = false;
                self.input.clear();
            }
            KeyCode::Enter => {
                let name = self.input.trim().to_string();
                self.input.clear();
                self.git_branch_new = false;
                if !name.is_empty() {
                    let dir = self.git_dir.clone();
                    match self.git.create_branch(&dir, &name) {
                        Ok(()) => {
                            self.toast(format!("Created {name}"), ToastLevel::Success);
                            self.refresh_git();
                        }
                        Err(e) => self.toast(e.to_string(), ToastLevel::Error),
                    }
                }
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.input.push(c);
            }
            _ => {}
        }
    }

    pub(crate) fn git_log_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let len = self.git_log.len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                let next = (self.git_log_sel + 1).min(len.saturating_sub(1));
                if next == self.git_log_sel && len > 0 {
                    self.git_focus = 2;
                } else {
                    self.git_log_sel = next;
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.git_log_sel == 0 {
                    self.git_focus = 0;
                } else {
                    self.git_log_sel -= 1;
                }
            }
            KeyCode::Char('c') => self.git_cherry_pick_sel(),
            KeyCode::Char('v') => self.git_revert_sel(),
            KeyCode::Char('g') => self.git_log_sel = 0,
            KeyCode::Char('G') => self.git_log_sel = len.saturating_sub(1),
            KeyCode::Char('R') => self.refresh_git(),
            _ => {}
        }
    }
}
