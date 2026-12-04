//! Key handlers — split per focus area to respect the 250-line rule.

use crossterm::event::{KeyCode, KeyEvent};

use super::app::{FilesTuiApp, Focus, Mode, View};

impl FilesTuiApp {
    pub(crate) fn normal_key(&mut self, key: KeyEvent) {
        // Track Ctrl hold for the chord hint overlay.
        self.ctrl_key(key);
        let ctrl = key
            .modifiers
            .contains(crossterm::event::KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('?') => self.help_open = !self.help_open,
            KeyCode::Char(c @ '1'..='9') if ctrl => self.ctrl_digit(c),
            KeyCode::Char(c) if ctrl && self.chord(c) => {}
            KeyCode::Char('k' | 'K')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.mode = Mode::Palette;
                self.input.clear();
                self.palette_sel = 0;
                self.palette_tab = 0;
            }
            // Ctrl+P in Agents opens the file picker (quick @-mention).
            KeyCode::Char('p' | 'P')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL)
                    && self.view == View::Agents =>
            {
                self.mode = Mode::FilePick;
                self.input.clear();
                self.pick_sel = 0;
            }
            KeyCode::Char('p' | 'P')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.mode = Mode::Palette;
                self.input.clear();
                self.palette_sel = 0;
                self.palette_tab = 0;
            }
            KeyCode::Char(':') => {
                self.mode = Mode::Palette;
                self.input.clear();
                self.palette_sel = 0;
                self.palette_tab = 0;
            }
            KeyCode::Char('/') => {
                self.mode = Mode::Filter;
                self.input = self.uc.filter().to_string();
            }
            KeyCode::Char('\\') if self.view == View::Files => self.open_content_search(),
            KeyCode::Esc => {
                self.help_open = false;
                if self.ctrl_held {
                    self.ctrl_held = false;
                    self.ctrl_held_at = None;
                }
            }
            KeyCode::Tab => self.cycle_focus(false),
            KeyCode::BackTab => self.cycle_focus(true),
            // Top-level tabs switch with number keys (single digit fires on
            // an 800ms timeout so two-digit `<tab><sub>` still works).
            KeyCode::Char(c @ '0'..='9') => self.digit_key(c),
            KeyCode::Char('t') if self.view == View::Files => self.toggle_view(),
            _ if self.help_open => {}
            _ if self.view == View::Git => self.git_key(key),
            _ if self.view == View::Agents => self.agents_key(key),
            _ if self.view == View::Tasks => self.tasks_key(key),
            _ if self.view == View::GitHub => self.gh_key(key),
            _ if self.view == View::Notes => self.notes_key(key),
            _ if self.view == View::Tools => self.tools_key(key),
            _ if self.view == View::Settings => self.settings_key(key),
            _ => match self.focus {
                Focus::List => self.list_key(key),
                Focus::Tree => self.tree_key(key),
                Focus::Preview | Focus::Inspector => self.preview_key(key),
            },
        }
    }

    pub(crate) fn list_key(&mut self, key: KeyEvent) {
        if self.accordion {
            return self.accordion_key(key);
        }
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => self.step_list(1, false),
            KeyCode::Char('k') | KeyCode::Up => self.step_list(-1, false),
            KeyCode::Char('g') => self.uc.jump(false),
            KeyCode::Char('G') => self.uc.jump(true),
            KeyCode::PageDown => self.step_list(self.page as isize, false),
            KeyCode::PageUp => self.step_list(-(self.page as isize), false),
            KeyCode::Char('u')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.step_list(-(self.page as isize / 2), false)
            }
            KeyCode::Char('d')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.step_list(self.page as isize / 2, false)
            }
            KeyCode::Char('b')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.step_list(-(self.page as isize), false)
            }
            KeyCode::Char('f')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.step_list(self.page as isize, false)
            }
            KeyCode::Char('~') => self.nav_home(),
            KeyCode::Char('h') => {
                if self.accordion && self.collapse_selected_dir() {
                    // collapsed inline — stay
                } else {
                    self.nav_parent();
                }
            }
            KeyCode::Left => self.focus_arrow(-1),
            KeyCode::Char('l') => {
                if self.selected_is_dir() {
                    self.accordion = true;
                    self.expand_selected_dir();
                } else {
                    let _ = self.uc.navigate_into();
                    self.after_nav();
                }
            }
            KeyCode::Right => self.focus_arrow(1),
            KeyCode::Char('H') => {
                self.tree.collapse_all();
                self.sync_tree();
                self.refresh_tree_rows();
            }
            KeyCode::Char('E') => self.expand_level(),
            KeyCode::Char('m') => self.pin_selected_entry(),
            KeyCode::Enter => self.enter_selected(),
            KeyCode::Char('a') => self.send_to_ai(),
            KeyCode::Char('r') => {
                self.mode = Mode::Rename;
                self.input = self
                    .uc
                    .selected_entry()
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
            }
            KeyCode::Char('o') => {
                self.mode = Mode::New(false);
                self.input.clear();
            }
            KeyCode::Char('O') => {
                self.mode = Mode::New(true);
                self.input.clear();
            }
            KeyCode::Char('v') => self.toggle_mark(),
            KeyCode::Char('V') => {
                self.marked.clear();
                self.batch_delete.clear();
            }
            KeyCode::Char('d') => {
                if !self.marked.is_empty() {
                    self.batch_delete = self.marked.iter().cloned().collect();
                    self.mode = Mode::ConfirmDelete;
                } else if self.settings.get("files.confirm_delete", "on") == "on" {
                    self.mode = Mode::ConfirmDelete;
                } else {
                    let _ = self.uc.delete_selected();
                    self.reload();
                }
            }
            KeyCode::Char('y') => self.uc.yank(false),
            KeyCode::Char('x') => self.uc.yank(true),
            KeyCode::Char('p') => self.paste(),
            KeyCode::Char('c') => self.copy_path(),
            KeyCode::Char('R') => {
                if !self.marked.is_empty() {
                    self.mode = Mode::BatchRename;
                    self.input.clear();
                } else {
                    self.reload();
                }
            }
            KeyCode::Char('.') => self.toggle_hidden(),
            KeyCode::Char('s') => self.cycle_sort(),
            KeyCode::Char('S') => self.flip_sort(),
            KeyCode::Char(' ') => self.peek_open = !self.peek_open,
            KeyCode::Char('F') => self.format_selected(),
            _ => {}
        }
    }
}

impl FilesTuiApp {
    /// `m` — pin the selected file/folder into the Places 📌 tab.
    pub(crate) fn pin_selected_entry(&mut self) {
        let Some(e) = self.uc.selected_entry() else {
            return;
        };
        let path = e.path.clone();
        if let Some(i) = self.pinned_dirs.iter().position(|p| *p == path) {
            self.pinned_dirs.remove(i);
        } else {
            self.pinned_dirs.insert(0, path);
        }
        self.persist_places();
    }
}
