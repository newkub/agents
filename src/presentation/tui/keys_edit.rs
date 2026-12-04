//! Key handlers — split per focus area to respect the 250-line rule.

use crossterm::event::{KeyCode, KeyEvent};

use super::app::{FilesTuiApp, Mode};

impl FilesTuiApp {
    pub(crate) fn edit_key(&mut self, key: KeyEvent) {
        use crossterm::event::KeyModifiers;
        if self.edit_completion_key(key) {
            return;
        }
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.preview_edit = false;
            }
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.save_edit();
            }
            KeyCode::Enter => {
                self.edit_buf.insert(self.edit_cur, char::from(10));
                self.edit_cur += 1;
            }
            KeyCode::Backspace => {
                if self.edit_cur > 0 {
                    self.edit_cur -= 1;
                    self.edit_buf.remove(self.edit_cur);
                }
            }
            KeyCode::Delete => {
                if self.edit_cur < self.edit_buf.len() {
                    self.edit_buf.remove(self.edit_cur);
                }
            }
            KeyCode::Left => self.edit_cur = self.edit_cur.saturating_sub(1),
            KeyCode::Right => self.edit_cur = (self.edit_cur + 1).min(self.edit_buf.len()),
            KeyCode::Up => {
                if let Some(p) = self.edit_buf[..self.edit_cur].rfind(char::from(10)) {
                    self.edit_cur = p;
                } else {
                    self.edit_cur = 0;
                }
            }
            KeyCode::Down => {
                if let Some(p) = self.edit_buf[self.edit_cur..].find(char::from(10)) {
                    self.edit_cur += p + 1;
                }
            }
            KeyCode::Home => {
                self.edit_cur = self.edit_buf[..self.edit_cur]
                    .rfind(char::from(10))
                    .map(|p| p + 1)
                    .unwrap_or(0);
            }
            KeyCode::End => {
                self.edit_cur = self.edit_buf[self.edit_cur..]
                    .find(char::from(10))
                    .map(|p| self.edit_cur + p)
                    .unwrap_or(self.edit_buf.len());
            }
            KeyCode::Char(c) => {
                self.edit_buf.insert(self.edit_cur, c);
                self.edit_cur += 1;
            }
            _ => {}
        }
        self.mark_edit();
    }
}
