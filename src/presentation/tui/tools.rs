//! Tools tab — key handling. Rendering lives in `tools_render.rs` /
//! `tools_usage.rs`; row type + pins in `tools_pins.rs`.

use super::app::{FilesTuiApp, View};

/// Tool row tuple: name, desc, commands, version, source, update, location.
pub(crate) type Row = (String, String, Vec<String>, String, String, String, String);

impl FilesTuiApp {
    /// Tools keys — j/k move · v version · u update · x run · R rescan · U usage.
    pub(crate) fn tools_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let len = self.tools.list().len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                if self.tools_usage {
                    self.cmd_sel = (self.cmd_sel + 1).min(2);
                } else if self.tool_sel + 1 >= len && len > 0 {
                    self.tool_focus = 2;
                } else {
                    self.tool_sel = (self.tool_sel + 1).min(len.saturating_sub(1));
                }
            }
            KeyCode::Char('k') | KeyCode::Up => {
                if self.tools_usage {
                    self.cmd_sel = self.cmd_sel.saturating_sub(1);
                } else if self.tool_sel == 0 {
                    self.tool_focus = 0;
                } else {
                    self.tool_sel -= 1;
                }
            }
            KeyCode::Char('g') => self.tool_sel = 0,
            KeyCode::Char('G') => self.tool_sel = len.saturating_sub(1),
            KeyCode::Enter => self.mode = super::app::Mode::ToolPeek,
            KeyCode::Left => self.tool_focus = self.tool_focus.saturating_sub(1),
            KeyCode::Right => self.tool_focus = (self.tool_focus + 1).min(2),
            KeyCode::Char('U') => {
                self.tools_usage = !self.tools_usage;
                self.cmd_sel = 0;
            }
            KeyCode::Char('h') => {
                if let Some(t) = self.tools.list().get(self.tool_sel) {
                    if let Some(c) = t.2.first() {
                        let (n, c) = (t.0.clone(), c.clone());
                        self.spawn_help(&n, &c);
                    }
                }
            }
            KeyCode::Char('x') => {
                if let Some(t) = self.tools.list().get(self.tool_sel) {
                    if let Some(c) = t.2.first() {
                        let (n, c) = (format!("{} (run)", t.0), c.clone());
                        self.spawn_run(&n, &c);
                        self.tools_usage = true;
                    }
                }
            }
            KeyCode::Char('p') => self.tool_pin_toggle(),
            KeyCode::Char('v') => self.tools.check_version(self.tool_sel),
            KeyCode::Char('u') => {
                let idx = self.tool_sel;
                self.tools_status_set("updating…".into());
                match self.tools.update(idx) {
                    Ok(out) => {
                        let tail = out
                            .lines()
                            .rev()
                            .find(|l| !l.trim().is_empty())
                            .unwrap_or("updated")
                            .to_string();
                        self.ensure_tools_scan();
                        self.tools_status_set(format!("updated: {tail}"));
                        self.toast("Tool updated", ratatui_ui::toast::ToastLevel::Success);
                    }
                    Err(e) => {
                        self.tools_status_set(e.to_string());
                        self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error);
                    }
                }
            }
            KeyCode::Char('R') => {
                self.ensure_tools_scan();
                self.tool_sel = 0;
            }
            KeyCode::Char('t') | KeyCode::Esc => self.view = View::Files,
            _ => {}
        }
    }

    fn tools_status_set(&mut self, msg: String) {
        self.tool_status = msg;
    }
}
