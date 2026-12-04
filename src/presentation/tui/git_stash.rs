//! Git stash sub-tab — list, push (message input), pop, drop.

use ratatui_ui::toast::ToastLevel;

use super::app::FilesTuiApp;

impl FilesTuiApp {
    /// Stash tab keys — s push, p pop, d drop, j/k move.
    pub(crate) fn git_stash_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let len = self.git_stash.len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                let next = (self.git_stash_sel + 1).min(len.saturating_sub(1));
                if next == self.git_stash_sel && len > 0 {
                    self.git_focus = 2;
                } else {
                    self.git_stash_sel = next;
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.git_stash_sel == 0 {
                    self.git_focus = 0;
                } else {
                    self.git_stash_sel -= 1;
                }
            }
            KeyCode::Char('g') => self.git_stash_sel = 0,
            KeyCode::Char('G') => self.git_stash_sel = len.saturating_sub(1),
            KeyCode::Char('s') => {
                self.git_stash_new = true;
                self.input.clear();
            }
            KeyCode::Char('p') => {
                let dir = self.git_dir.clone();
                match self.git.stash_pop(&dir) {
                    Ok(()) => {
                        self.toast("Stash popped", ToastLevel::Success);
                        self.refresh_git();
                    }
                    Err(e) => self.toast(e.to_string(), ToastLevel::Error),
                }
            }
            KeyCode::Char('d') => {
                let dir = self.git_dir.clone();
                match self.git.stash_drop(&dir) {
                    Ok(()) => {
                        self.toast("Stash dropped", ToastLevel::Success);
                        self.refresh_git();
                    }
                    Err(e) => self.toast(e.to_string(), ToastLevel::Error),
                }
            }
            KeyCode::Char('R') => self.refresh_git(),
            _ => {}
        }
    }

    /// Stash push message input — Enter pushes, Esc cancels.
    pub(crate) fn git_stash_new_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => {
                self.git_stash_new = false;
                self.input.clear();
            }
            KeyCode::Enter => {
                let msg = self.input.trim().to_string();
                self.input.clear();
                self.git_stash_new = false;
                let dir = self.git_dir.clone();
                match self
                    .git
                    .stash_push(&dir, if msg.is_empty() { "wip" } else { &msg })
                {
                    Ok(()) => {
                        self.toast("Stashed", ToastLevel::Success);
                        self.refresh_git();
                    }
                    Err(e) => self.toast(e.to_string(), ToastLevel::Error),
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

    /// (Re)load the stash list.
    pub(crate) fn refresh_stash(&mut self) {
        let dir = self.git_dir.clone();
        self.git_stash = self.git.stash_list(&dir).unwrap_or_default();
        if self.git_stash_sel >= self.git_stash.len() {
            self.git_stash_sel = self.git_stash.len().saturating_sub(1);
        }
    }
}
