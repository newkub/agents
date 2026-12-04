//! File-operation helpers for [`FilesUseCase`] actions triggered by keys —
//! split from `keys.rs` to keep files under the 250-line rule.

use ratatui_ui::toast::ToastLevel;

use super::app::FilesTuiApp;

impl FilesTuiApp {
    pub(crate) fn step_list(&mut self, delta: isize, wrap: bool) {
        self.uc.move_selection(delta, wrap);
        self.ensure_selected_visible();
    }

    pub(crate) fn nav_parent(&mut self) {
        if self.uc.navigate_up().unwrap_or(false) {
            self.after_nav();
        }
    }

    pub(crate) fn open_selected(&mut self) {
        let result = self.uc.open_selected();
        self.run_op(result);
        self.after_nav();
    }

    /// `Enter` — dirs navigate; files preview on first press, open with the
    /// OS handler on a second press within 600ms.
    pub(crate) fn enter_selected(&mut self) {
        if self.selected_is_dir() {
            self.last_enter = None;
            self.open_selected();
            return;
        }
        let dbl = self
            .last_enter
            .map(|t| t.elapsed() < std::time::Duration::from_millis(600))
            .unwrap_or(false);
        if dbl {
            self.last_enter = None;
            self.open_selected();
        } else {
            self.last_enter = Some(std::time::Instant::now());
            self.toast("Enter again to open · a = send to AI", ToastLevel::Info);
        }
    }

    /// `a` — hand the selected file to the agent: creates a task in the
    /// board and messages the active session (spawning one if needed).
    pub(crate) fn send_to_ai(&mut self) {
        let Some(entry) = self.uc.selected_entry() else {
            return;
        };
        let name = entry.name.clone();
        let path = entry.path.clone();
        let is_dir = entry.is_dir();
        let added = self.tasks.add(&format!("🔍 {name}"));
        if self.agents.active().is_none() {
            self.agents
                .create(&format!("file-{}", self.agents.len() + 1), self.uc.cwd());
        }
        let kind = if is_dir { "directory" } else { "file" };
        let msg = format!(
            "Task: review the {kind} `{}` — summarize what it does and suggest improvements.",
            path.display()
        );
        self.agent_send_async(&msg);
        self.toast(
            if added {
                format!("'{name}' → task + agent")
            } else {
                format!("'{name}' → agent")
            },
            ToastLevel::Success,
        );
    }

    pub(crate) fn paste(&mut self) {
        match self.uc.paste() {
            Ok(n) if n > 0 => {
                self.toast(format!("Pasted {n} item(s)"), ToastLevel::Success);
                self.after_nav_soft();
            }
            Ok(_) => self.toast("Clipboard is empty", ToastLevel::Info),
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }

    pub(crate) fn copy_path(&mut self) {
        match self.uc.copy_path_to_clipboard() {
            Ok(()) => self.toast("Path copied to clipboard", ToastLevel::Success),
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }

    pub(crate) fn reload(&mut self) {
        let result = self.uc.reload();
        self.run_op(result);
        self.after_nav_soft();
    }

    pub(crate) fn toggle_hidden(&mut self) {
        let result = self.uc.toggle_hidden();
        self.run_op(result);
        self.tree.clear();
        self.after_nav_soft();
    }

    pub(crate) fn cycle_sort(&mut self) {
        let result = self.uc.cycle_sort();
        self.run_op(result);
        self.after_nav_soft();
    }

    pub(crate) fn flip_sort(&mut self) {
        let result = self.uc.flip_sort();
        self.run_op(result);
        self.after_nav_soft();
    }

    /// Format the selected file with the detected formatter.
    pub(crate) fn format_selected(&mut self) {
        let Some(entry) = self.uc.selected_entry() else {
            return;
        };
        let path = entry.path.clone();
        match crate::adapters::formatter::format_file(&path) {
            Ok(tool) => {
                self.toast(format!("Formatted with {tool}"), ToastLevel::Success);
                self.reload();
            }
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }

    /// `H` — toggle hex-dump view of the selected file.
    pub(crate) fn toggle_hex(&mut self) {
        self.preview_hex = !self.preview_hex;
        self.preview_diff = false;
        self.preview_edit = false;
        self.preview_scroll = 0;
    }

    /// Toggle the center preview between content and git diff.
    pub(crate) fn toggle_preview_diff(&mut self) {
        self.preview_diff = !self.preview_diff;
        self.preview_diff_text = None;
        self.preview_scroll = 0;
        if self.preview_diff {
            if let Some(entry) = self.uc.selected_entry() {
                let rel = entry
                    .path
                    .strip_prefix(&self.git_dir)
                    .map(|p| p.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"))
                    .unwrap_or_default();
                self.preview_diff_text = self.git.diff(&self.git_dir, Some(&rel)).ok();
            }
        }
    }

    pub(crate) fn ensure_selected_visible(&mut self) {
        let visible = self.uc.visible();
        if let Some(pos) = visible
            .iter()
            .position(|(_, i)| *i == self.uc.selected_index())
        {
            let page = self.page.max(1);
            if pos < self.list_scroll {
                self.list_scroll = pos;
            } else if pos >= self.list_scroll + page {
                self.list_scroll = pos + 1 - page;
            }
        }
    }
}

impl FilesTuiApp {
    /// `~` — jump to the home directory (yazi-style).
    pub(crate) fn nav_home(&mut self) {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(std::path::PathBuf::from);
        if let Some(h) = home {
            if self.uc.navigate_to(&h).is_ok() {
                self.after_nav();
            }
        }
    }
}
