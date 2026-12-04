//! Key handlers — split per focus area to respect the 250-line rule.

use crossterm::event::{KeyCode, KeyEvent};

use super::app::{FilesTuiApp, Focus};

impl FilesTuiApp {
    pub(crate) fn preview_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => self.preview_scroll += 1,
            KeyCode::Char('k') | KeyCode::Up => {
                self.preview_scroll = self.preview_scroll.saturating_sub(1);
            }
            KeyCode::PageDown => self.preview_scroll += self.page as u16,
            KeyCode::PageUp => {
                self.preview_scroll = self.preview_scroll.saturating_sub(self.page as u16);
            }
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Char('p') => {
                self.focus = Focus::List;
            }
            KeyCode::Char('t') => self.focus = Focus::Tree,
            KeyCode::Char('d') => self.toggle_preview_diff(),
            KeyCode::Char('H') => self.toggle_hex(),
            KeyCode::Char('F') => self.format_selected(),
            KeyCode::Char('e') => self.toggle_edit(),
            KeyCode::Char('[') => self.insp_tab = (self.insp_tab + 2) % 3,
            KeyCode::Char(']') => self.insp_tab = (self.insp_tab + 1) % 3,
            _ => {}
        }
    }
}
