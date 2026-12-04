//! Key dispatch for [`FilesTuiApp`] — normal-mode bindings live here;
//! modal input lives in `input.rs`, pointer input in `mouse.rs`.

use crossterm::event::KeyEvent;
use ratatui_ui::toast::ToastLevel;

use super::app::{FilesTuiApp, GitTab, Mode, View};

/// Which modal text operation `input` is feeding.
#[derive(Debug, Clone, Copy)]
pub(crate) enum TextOp {
    /// Rename selected entry.
    Rename,
    /// Create entry (`true` = directory).
    New(bool),
    /// Git tab commit message.
    GitCommit,
    /// `R` batch rename pattern over marked files.
    BatchRename,
}

impl FilesTuiApp {
    /// Dispatch a key event based on the current mode.
    pub(crate) fn handle_key(&mut self, key: KeyEvent) {
        match self.mode.clone() {
            Mode::Normal => self.normal_key(key),
            Mode::Filter => self.filter_key(key),
            Mode::Rename => self.rename_key(key),
            Mode::BatchRename => self.text_key(key, TextOp::BatchRename),
            Mode::New(is_dir) => self.new_key(key, is_dir),
            Mode::ConfirmDelete => self.confirm_key(key),
            Mode::GitCommit => self.text_key(key, TextOp::GitCommit),
            Mode::AgentChat => self.agents_chat_key(key),
            Mode::TaskNew => self.tasks_new_key(key),
            Mode::NoteNew => self.notes_new_key(key),
            Mode::Palette => self.palette_key(key),
            Mode::Ask => self.ask_key(key),
            Mode::PreviewEdit => self.edit_key(key),
            Mode::NoteFilter => self.note_filter_key(key),
            Mode::AgentRename => self.agent_rename_key(key),
            Mode::TaskRename => self.task_rename_key(key),
            Mode::TaskNote => self.task_note_key(key),
            Mode::TaskDue => self.task_due_key(key),
            Mode::ContentSearch => self.content_search_key(key),
            Mode::FilePick => self.file_pick_key(key),
            Mode::TaskPick => self.task_pick_key(key),
            Mode::Usage => self.usage_key(key),
            Mode::ToolPeek => self.tool_peek_key(key),
        }
    }

    /// Ctrl held/released — drives the chord hint overlay.
    pub(crate) fn ctrl_key(&mut self, key: KeyEvent) {
        use crossterm::event::ModifierKeyCode;
        use crossterm::event::{KeyCode, KeyEventKind};
        if matches!(
            key.code,
            KeyCode::Modifier(ModifierKeyCode::LeftControl | ModifierKeyCode::RightControl)
        ) {
            self.ctrl_held = key.kind != KeyEventKind::Release;
            if self.ctrl_held {
                self.ctrl_held_at = Some(std::time::Instant::now());
            }
        }
    }

    /// Surface a `Result` as a toast on error.
    pub(crate) fn run_op(&mut self, result: crate::shared::kernel::Result<()>) {
        if let Err(e) = result {
            self.toast(e.to_string(), ToastLevel::Error);
        }
    }

    /// Two-digit tab nav: first digit arms a sub-tab pick (800ms window),
    /// second completes `top*10+sub` → e.g. `51` = GitHub › PRs.
    pub(crate) fn digit_key(&mut self, c: char) {
        let d = c.to_digit(10).unwrap_or(0) as u8;
        if let Some((tens, at)) = self.pending_digit {
            if at.elapsed() < std::time::Duration::from_millis(800) && d > 0 {
                self.pending_digit = None;
                self.goto_tab_sub(tens, d);
                return;
            }
        }
        self.pending_digit = Some((d, std::time::Instant::now()));
    }

    /// `Ctrl+<digit>` — instant top-level tab switch.
    pub(crate) fn ctrl_digit(&mut self, c: char) {
        let d = c.to_digit(10).unwrap_or(0) as u8;
        self.pending_digit = None;
        self.goto_tab_sub(d, 0);
    }

    /// `Ctrl+<letter>` global chords — tab jumps + panel shortcuts.
    /// Returns true when consumed (falls through when already on target
    /// so the view's own Ctrl+key bindings still work).
    pub(crate) fn chord(&mut self, c: char) -> bool {
        if c == 'i' {
            self.goto_tab_sub(3, 0);
            self.agent_right = 0;
            self.agent_focus = 2;
            return true;
        }
        let Some(&(_, view, _)) = super::meta::CHORDS.iter().find(|(k, _, _)| *k == c) else {
            return false;
        };
        if self.view == view {
            return false;
        }
        if let Some(top) = super::meta::TABS
            .iter()
            .position(|(v, _)| *v == view)
            .map(|i| i as u8 + 1)
        {
            self.goto_tab_sub(top, 0);
        }
        true
    }

    /// Called every tick — fires the single-digit view switch on timeout
    /// and auto-hides the Ctrl chord hint.
    pub(crate) fn flush_pending_digit(&mut self) {
        let Some((d, at)) = self.pending_digit else {
            return;
        };
        if at.elapsed() >= std::time::Duration::from_millis(800) {
            self.pending_digit = None;
            self.goto_tab_sub(d, 0);
        }
        if self
            .ctrl_held_at
            .is_some_and(|t| t.elapsed() > std::time::Duration::from_millis(1500))
        {
            self.ctrl_held = false;
            self.ctrl_held_at = None;
        }
    }

    /// `top` = tab number (1-8 = `meta::TABS`, 9 = Debug), `sub` = sub-tab
    /// index (0 = just switch).
    pub(crate) fn goto_tab_sub(&mut self, top: u8, sub: u8) {
        const V: [View; 9] = [
            View::Files,
            View::Git,
            View::Agents,
            View::Tasks,
            View::GitHub,
            View::Notes,
            View::Tools,
            View::Settings,
            View::Debug,
        ];
        if top == 0 {
            return;
        }
        let Some(view) = V.get(top.saturating_sub(1) as usize).copied() else {
            return;
        };
        self.view = view;
        match view {
            View::Git => {
                if (1..=6).contains(&sub) {
                    self.git_tab = GitTab::ALL[(sub - 1) as usize];
                    self.git_focus = 1;
                }
                self.refresh_git();
            }
            View::Agents => {
                if (1..=4).contains(&sub) {
                    match sub {
                        1 => self.agent_left = 0,
                        2 => self.agent_left = 1,
                        3 => self.agent_right = 0,
                        _ => self.agent_right = 1,
                    }
                    self.agent_focus = if sub <= 2 { 0 } else { 2 };
                }
            }
            View::Tasks => self.task_focus = 1,
            View::GitHub => {
                self.gh_focus = 1;
                self.refresh_gh();
                if (1..=7).contains(&sub) {
                    self.gh_tab = crate::presentation::tui::github::GhTab::ALL[(sub - 1) as usize];
                    self.refresh_gh();
                }
            }
            View::Notes => self.note_focus = 0,
            View::Tools => {
                self.tool_focus = 1;
                self.ensure_tools_scan();
            }
            _ => {}
        }
    }

    /// Usage modal — j/k move section, g/G ends, q/Esc close.
    pub(crate) fn usage_key(&mut self, key: KeyEvent) {
        use crossterm::event::KeyCode;
        let len = super::meta::usage_sections().len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                self.usage_sel = (self.usage_sel + 1).min(len.saturating_sub(1));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.usage_sel = self.usage_sel.saturating_sub(1);
            }
            KeyCode::Char('g') => self.usage_sel = 0,
            KeyCode::Char('G') => self.usage_sel = len.saturating_sub(1),
            KeyCode::Char('q') | KeyCode::Esc | KeyCode::Enter => self.mode = Mode::Normal,
            _ => {}
        }
    }

    /// Tool detail modal — same verbs as the tools tab.
    pub(crate) fn tool_peek_key(&mut self, key: KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.mode = Mode::Normal,
            KeyCode::Char('x') => {
                self.mode = Mode::Normal;
                if let Some(t) = self.tools.list().get(self.tool_sel) {
                    if let Some(c) = t.2.first() {
                        let (n, c) = (format!("{} (run)", t.0), c.clone());
                        self.spawn_run(&n, &c);
                    }
                }
            }
            KeyCode::Char('h') => {
                self.mode = Mode::Normal;
                if let Some(t) = self.tools.list().get(self.tool_sel) {
                    if let Some(c) = t.2.first() {
                        let (n, c) = (t.0.clone(), c.clone());
                        self.spawn_help(&n, &c);
                    }
                }
            }
            KeyCode::Char('v') => {
                self.tools.check_version(self.tool_sel);
            }
            KeyCode::Char('p') => self.tool_pin_toggle(),
            _ => {}
        }
    }
}
