//! Task edit inputs — rename/note/due (`Mode::Task*`). Split from
//! `tasks.rs` for the 250-line rule.

use super::app::{FilesTuiApp, Mode};

impl FilesTuiApp {
    /// `e` rename-task input — `Mode::TaskRename`.
    pub(crate) fn task_rename_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Enter => {
                let title = self.input.trim().to_string();
                if !title.is_empty() {
                    self.tasks.rename_sel(&title);
                }
                self.mode = Mode::Normal;
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(c) => self.input.push(c),
            _ => {}
        }
    }
}

impl FilesTuiApp {
    /// `o` — edit selected task's notes (`Mode::TaskNote`).
    pub(crate) fn task_note_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.input.clear();
            }
            KeyCode::Enter => {
                let note = self.input.clone();
                self.input.clear();
                self.mode = Mode::Normal;
                self.tasks.set_note(&note);
                self.toast("Note saved", ratatui_ui::toast::ToastLevel::Success);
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
}

impl FilesTuiApp {
    /// `u` — set selected task's due date (`YYYY-MM-DD`, empty clears).
    pub(crate) fn task_due_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.input.clear();
            }
            KeyCode::Enter => {
                let due = self.input.trim().to_string();
                self.input.clear();
                self.mode = Mode::Normal;
                self.tasks.set_due(&due);
                self.toast("Due saved", ratatui_ui::toast::ToastLevel::Success);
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
}
