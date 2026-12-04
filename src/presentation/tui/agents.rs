//! Agents tab — key handling. Rendering lives in `agents_render.rs`,
//! slash commands + history recall in `agents_cmds.rs`. ZeroClaw-backed.

use super::app::{FilesTuiApp, Mode};

impl FilesTuiApp {
    /// Agents tab key handling (Normal mode).
    pub(crate) fn agents_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        if !self.agent_approvals.is_empty() {
            self.agent_approval_key(key);
            return;
        }
        match key.code {
            // Sidebar tab switching: `,`/`.` left (files|sessions),
            // `-`/`=` right (info|tasks), `Tab` cycles panel focus.
            KeyCode::Tab => {
                self.agent_focus = (self.agent_focus + 1) % 3;
            }
            KeyCode::BackTab => {
                self.agent_focus = (self.agent_focus + 2) % 3;
            }
            KeyCode::Left => {
                self.agent_focus = self.agent_focus.saturating_sub(1);
            }
            KeyCode::Right => {
                self.agent_focus = (self.agent_focus + 1).min(2);
            }
            KeyCode::Char(',') | KeyCode::Char('.') => {
                self.agent_left = 1 - self.agent_left;
            }
            KeyCode::Char('-') | KeyCode::Char('=') => {
                self.agent_right = 1 - self.agent_right;
            }
            KeyCode::Char('j') | KeyCode::Down => self.agent_nav(1),
            KeyCode::Char('k') | KeyCode::Up => self.agent_nav(-1),
            KeyCode::Char('g') => self.agent_nav_top(),
            KeyCode::Char('G') => self.agent_nav_bottom(),
            KeyCode::Enter if self.agent_focus == 0 && self.agent_left == 0 => {
                self.file_to_chat();
            }
            KeyCode::Char('a') if self.agent_left == 0 => self.send_to_ai(),
            KeyCode::Char('t') if self.agent_focus == 2 && self.agent_right == 1 => {
                self.mode = Mode::TaskNew;
                self.input.clear();
            }
            KeyCode::Char(' ') if self.agent_focus == 2 && self.agent_right == 1 => {
                self.tasks.cycle_status();
            }
            KeyCode::Char('i') => {
                self.mode = super::app::Mode::AgentChat;
                self.input.clear();
                self.agent_hist_sel = None;
            }
            KeyCode::Char('n') => {
                self.agents
                    .create(&format!("session-{}", self.agents.len() + 1), self.uc.cwd());
            }
            KeyCode::Char('d') => self.agents.delete_sel(),
            KeyCode::Char('e') => self.agents_export(),
            KeyCode::Char('E') => self.agents_export_all(),
            KeyCode::Char('r') => {
                self.mode = Mode::AgentRename;
                self.input.clear();
            }
            KeyCode::Char('x') => self.agent_cancel(),
            KeyCode::Char('R') => {
                self.agents.status = "refreshed".into();
            }
            _ => {}
        }
    }

    /// `r` rename-session input — `Mode::AgentRename`.
    pub(crate) fn agent_rename_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Enter => {
                let name = self.input.trim().to_string();
                if !name.is_empty() {
                    self.agents.rename_sel(&name);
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

    /// j/k routed to the focused Agents panel: left sidebar (sessions or
    /// files), chat (no-op), right sidebar (info scroll / task list).
    pub(crate) fn agent_nav(&mut self, delta: isize) {
        match self.agent_focus {
            0 if self.agent_left == 0 => {
                self.uc.move_selection(delta, false);
                self.ensure_selected_visible();
            }
            0 => {
                for _ in 0..delta.unsigned_abs() {
                    if delta > 0 {
                        self.agents.move_sel(1);
                    } else {
                        self.agents.move_sel(-1);
                    }
                }
            }
            2 if self.agent_right == 1 => {
                let n = self.tasks.current().map(|(_, t)| t.len()).unwrap_or(0);
                self.tasks.task_sel = if delta > 0 {
                    (self.tasks.task_sel + 1).min(n.saturating_sub(1))
                } else {
                    self.tasks.task_sel.saturating_sub(1)
                };
            }
            _ => {}
        }
    }

    /// `g`/`G` — jump to first/last row of the focused panel.
    pub(crate) fn agent_nav_top(&mut self) {
        match self.agent_focus {
            0 if self.agent_left == 0 => {
                for _ in 0..self.uc.entries().len() {
                    self.uc.move_selection(-1, false);
                }
            }
            0 => {
                for _ in 0..self.agents.len() {
                    self.agents.move_sel(-1);
                }
            }
            2 if self.agent_right == 1 => self.tasks.task_sel = 0,
            _ => {}
        }
    }

    pub(crate) fn agent_nav_bottom(&mut self) {
        match self.agent_focus {
            0 if self.agent_left == 0 => {
                for _ in 0..self.uc.entries().len() {
                    self.uc.move_selection(1, false);
                }
            }
            0 => {
                for _ in 0..self.agents.len() {
                    self.agents.move_sel(1);
                }
            }
            2 if self.agent_right == 1 => {
                let n = self.tasks.current().map(|(_, t)| t.len()).unwrap_or(0);
                self.tasks.task_sel = n.saturating_sub(1);
            }
            _ => {}
        }
    }
}
