//! Modal text-input handling (filter, rename, create, confirm).

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::app::{FilesTuiApp, Mode};
use super::keys::TextOp;

impl FilesTuiApp {
    /// Handle a key while in `Filter` mode.
    pub(crate) fn filter_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.uc.set_filter("");
                self.input.clear();
            }
            KeyCode::Enter => {
                self.mode = Mode::Normal;
                let q = self.input.clone();
                self.uc.set_filter(&q);
            }
            KeyCode::Backspace => {
                self.input.pop();
                let q = self.input.clone();
                self.uc.set_filter(&q);
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input.push(c);
                let q = self.input.clone();
                self.uc.set_filter(&q);
            }
            _ => {}
        }
    }

    /// Handle a key while in `Rename` mode.
    pub(crate) fn rename_key(&mut self, key: KeyEvent) {
        self.text_key(key, TextOp::Rename);
    }

    /// Handle a key while in `New` mode.
    pub(crate) fn new_key(&mut self, key: KeyEvent, is_dir: bool) {
        self.text_key(key, TextOp::New(is_dir));
    }

    /// Handle a key while in `ConfirmDelete` mode.
    pub(crate) fn confirm_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Enter => {
                self.mode = Mode::Normal;
                if !self.batch_delete.is_empty() {
                    let paths = std::mem::take(&mut self.batch_delete);
                    let n = paths.len();
                    let result = self.uc.delete_paths(&paths);
                    for p in &paths {
                        self.marked.remove(p);
                    }
                    self.run_op(result.map(|_| ()));
                    self.toast(
                        format!("Deleted {n} item(s)"),
                        ratatui_ui::toast::ToastLevel::Success,
                    );
                } else {
                    let result = self.uc.delete_selected();
                    self.run_op(result);
                }
            }
            KeyCode::Char('n') | KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.batch_delete.clear();
            }
            _ => {}
        }
    }

    pub(crate) fn text_key(&mut self, key: KeyEvent, op: TextOp) {
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Enter => {
                let name = self.input.trim().to_string();
                self.mode = Mode::Normal;
                if name.is_empty() {
                    return;
                }
                let result = match op {
                    TextOp::Rename => self.uc.rename_selected(&name),
                    TextOp::New(is_dir) => self.uc.create(&name, is_dir),
                    TextOp::BatchRename => {
                        let paths: Vec<std::path::PathBuf> = self.marked.iter().cloned().collect();
                        let n = paths.len();
                        match self.uc.rename_batch(&name, &paths) {
                            Ok(done) => {
                                self.marked.clear();
                                self.toast(
                                    format!("Renamed {done}/{n} item(s)"),
                                    ratatui_ui::toast::ToastLevel::Success,
                                );
                            }
                            Err(e) => {
                                self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error)
                            }
                        }
                        return;
                    }
                    TextOp::GitCommit => {
                        self.git_commit_text(&name);
                        return;
                    }
                };
                self.run_op(result);
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input.push(c);
            }
            _ => {}
        }
    }
}
