//! Tasks tab — key handling. Rendering lives in `tasks_render.rs`;
//! edit-mode keys in `tasks_edit.rs`.

use super::app::{FilesTuiApp, Mode};

impl FilesTuiApp {
    /// Tasks tab key handling (Normal mode).
    pub(crate) fn tasks_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let ntask = self.tasks.current().map(|(_, t)| t.len()).unwrap_or(0);
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                if self.task_focus == 0 {
                    let np = self.tasks.projects.len();
                    self.tasks.proj_sel = (self.tasks.proj_sel + 1).min(np.saturating_sub(1));
                    if self.tasks.proj_sel + 1 >= np && np > 0 {
                        self.task_focus = 1;
                    }
                } else {
                    let next = (self.tasks.task_sel + 1).min(ntask.saturating_sub(1));
                    if next == self.tasks.task_sel && ntask > 0 {
                        // at bottom — stay (board is rightmost)
                    } else {
                        self.tasks.task_sel = next;
                    }
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.task_focus == 0 {
                    self.tasks.proj_sel = self.tasks.proj_sel.saturating_sub(1);
                } else if self.tasks.task_sel == 0 {
                    self.task_focus = 0;
                } else {
                    self.tasks.task_sel -= 1;
                }
            }
            KeyCode::Char('h') => self.tasks.move_proj(-1),
            KeyCode::Char('l') => self.tasks.move_proj(1),
            KeyCode::Left => self.task_focus = 0,
            KeyCode::Right => self.task_focus = 1,
            KeyCode::Char('g') => self.tasks.task_sel = 0,
            KeyCode::Char('G') => self.tasks.task_sel = ntask.saturating_sub(1),
            KeyCode::Char('n') => {
                self.mode = super::app::Mode::TaskNew;
                self.input.clear();
            }
            KeyCode::Char('x') | KeyCode::Char(' ') => self.tasks.cycle_status(),
            KeyCode::Char('p') => self.tasks.cycle_priority(),
            KeyCode::Char('[') => self.tasks.move_col(-1),
            KeyCode::Char(']') => self.tasks.move_col(1),
            KeyCode::Char('d') => self.tasks.delete_sel(),
            KeyCode::Char('u') => {
                self.mode = Mode::TaskDue;
                self.input = self.tasks.selected_due().unwrap_or_default();
            }
            KeyCode::Char('o') => {
                self.mode = Mode::TaskNote;
                self.input = self.tasks.selected_note().unwrap_or_default();
            }
            KeyCode::Char('e') => {
                self.mode = Mode::TaskRename;
                self.input.clear();
            }
            KeyCode::Char('v') => self.tasks.kanban = !self.tasks.kanban,
            KeyCode::Char('R') => {
                self.tasks = crate::adapters::tasks::TaskBoard::load(self.uc.cwd());
            }
            _ => {}
        }
    }

    /// New-task title input — `Mode::TaskNew`.
    pub(crate) fn tasks_new_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => {
                self.mode = super::app::Mode::Normal;
                self.input.clear();
            }
            KeyCode::Enter => {
                let title = self.input.trim().to_string();
                self.input.clear();
                self.mode = super::app::Mode::Normal;
                if !title.is_empty() && self.tasks.add(&title) {
                    self.tasks.task_sel = self
                        .tasks
                        .current()
                        .map(|(_, t)| t.len().saturating_sub(1))
                        .unwrap_or(0);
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
}
