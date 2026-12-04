//! Notes tab — key handling + note listing helpers.
//! Rendering/templates/export live in `notes_render.rs`.

use super::app::{FilesTuiApp, Mode};

impl FilesTuiApp {
    /// Notes filtered by `note_filter` (case-insensitive substring).
    /// Notes matching the filter — name OR content substring.
    pub(crate) fn note_rows(&self) -> Vec<(String, std::path::PathBuf, u64)> {
        let f = self.note_filter.to_lowercase();
        if f.is_empty() {
            return self.notes_cache.clone();
        }
        self.notes_cache
            .iter()
            .filter(|n| {
                n.0.to_lowercase().contains(&f)
                    || std::fs::read_to_string(&n.1)
                        .map(|c| c.to_lowercase().contains(&f))
                        .unwrap_or(false)
            })
            .cloned()
            .collect()
    }

    /// `/` filter input keys.
    pub(crate) fn note_filter_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.note_filter.clear();
                self.note_sel = 0;
            }
            KeyCode::Enter => self.mode = Mode::Normal,
            KeyCode::Backspace => {
                self.note_filter.pop();
                self.note_sel = 0;
            }
            KeyCode::Char(c) => {
                self.note_filter.push(c);
                self.note_sel = 0;
            }
            _ => {}
        }
    }

    /// Notes tab keys (Normal mode).
    pub(crate) fn notes_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let notes = self.note_rows();
        let len = notes.len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                if self.note_focus == 1 {
                    self.note_scroll += 1;
                } else if self.note_sel + 1 >= len && len > 0 {
                    self.note_focus = 1;
                } else {
                    self.note_sel = (self.note_sel + 1).min(len.saturating_sub(1));
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.note_focus == 1 {
                    if self.note_scroll == 0 {
                        self.note_focus = 0;
                    } else {
                        self.note_scroll -= 1;
                    }
                } else {
                    self.note_sel = self.note_sel.saturating_sub(1);
                }
            }
            KeyCode::Left => self.note_focus = 0,
            KeyCode::Right => self.note_focus = 1,
            KeyCode::Char('g') => self.note_sel = 0,
            KeyCode::Char('G') => self.note_sel = len.saturating_sub(1),
            KeyCode::Char('n') => {
                self.mode = Mode::NoteNew;
                self.input.clear();
            }
            KeyCode::Char('d') => {
                if let Some(n) = notes.get(self.note_sel) {
                    let _ = self.notes.delete(&n.1);
                    self.refresh_notes_cache();
                    self.note_sel = self.note_sel.min(len.saturating_sub(1));
                }
            }
            KeyCode::Char('e') => self.notes_edit_selected(),
            KeyCode::Char('c') => self.notes_copy_path(),
            KeyCode::Char('O') => self.notes_reveal(),
            KeyCode::Char('E') => self.notes_export_all(),
            KeyCode::Char('/') => {
                self.mode = Mode::NoteFilter;
            }
            KeyCode::Char('R') => {}
            KeyCode::Char('t') | KeyCode::Esc => self.view = super::app::View::Files,
            _ => {}
        }
    }

    /// New-note title input — `Mode::NoteNew`.
    pub(crate) fn notes_new_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Enter => {
                let name = self.input.trim().to_string();
                self.input.clear();
                self.mode = Mode::Normal;
                if !name.is_empty() {
                    let path = self.notes.create(&name);
                    self.apply_note_template(&name, &path);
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

    /// Open the selected note in the default editor.
    pub(crate) fn notes_edit_selected(&mut self) {
        let notes = self.note_rows();
        let Some(n) = notes.get(self.note_sel) else {
            return;
        };
        let path = n.1.clone();
        match open::that(&path) {
            Ok(()) => self.toast("Opened in editor", ratatui_ui::toast::ToastLevel::Success),
            Err(e) => self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error),
        }
    }
}

impl FilesTuiApp {
    /// `c` — copy the selected note's path to the clipboard.
    pub(crate) fn notes_copy_path(&mut self) {
        let notes = self.note_rows();
        let Some(n) = notes.get(self.note_sel) else {
            return;
        };
        match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(n.1.display().to_string())) {
            Ok(()) => self.toast("Path copied", ratatui_ui::toast::ToastLevel::Success),
            Err(e) => self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error),
        }
    }
}

impl FilesTuiApp {
    /// `O` — reveal the selected note's folder in the file manager.
    pub(crate) fn notes_reveal(&mut self) {
        let notes = self.note_rows();
        let Some(n) = notes.get(self.note_sel) else {
            return;
        };
        let target =
            n.1.parent()
                .map(std::path::Path::to_path_buf)
                .unwrap_or(n.1.clone());
        match open::that(&target) {
            Ok(()) => self.toast("Revealed", ratatui_ui::toast::ToastLevel::Success),
            Err(e) => self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error),
        }
    }
}
