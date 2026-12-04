//! Mouse handling for [`FilesTuiApp`] — zone-based hit-testing.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use super::app::{FilesTuiApp, Focus, View};
use super::mouse_zones::contains;
use super::state::{MouseZone, ZoneKind};

impl FilesTuiApp {
    /// Handle a mouse event — wheel scrolling and left-click selection.
    pub(crate) fn handle_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::ScrollUp => self.zone_scroll(-3, mouse.column, mouse.row),
            MouseEventKind::ScrollDown => self.zone_scroll(3, mouse.column, mouse.row),
            MouseEventKind::Down(MouseButton::Left)
                if !self.zone_click(mouse.column, mouse.row) =>
            {
                self.legacy_click(mouse.column, mouse.row);
            }
            _ => {}
        }
    }

    /// Topmost zone under the point (later registrations win).
    fn zone_at(&self, col: u16, row: u16) -> Option<&MouseZone> {
        self.mouse_zones
            .iter()
            .rev()
            .find(|z| contains(z.area, col, row))
    }

    fn zone_click(&mut self, col: u16, row: u16) -> bool {
        let Some(zone) = self.zone_at(col, row) else {
            return false;
        };
        let kind = zone.kind;
        match kind {
            ZoneKind::Tab(i) => {
                self.goto_tab_sub(i as u8 + 1, 0);
                true
            }
            ZoneKind::Panel(p) | ZoneKind::Scroll(p) => {
                self.set_panel_focus(p);
                true
            }
            ZoneKind::Item { panel, content } => {
                self.set_panel_focus(panel);
                let rel = row.saturating_sub(content.y) as usize;
                self.select_panel_row(panel, rel);
                true
            }
        }
    }

    fn zone_scroll(&mut self, delta: isize, col: u16, row: u16) {
        let Some(zone) = self.zone_at(col, row) else {
            if self.view == View::Files {
                self.scroll_files_focus(delta);
            }
            return;
        };
        match zone.kind {
            ZoneKind::Item { panel, .. } | ZoneKind::Panel(panel) | ZoneKind::Scroll(panel) => {
                self.scroll_panel(panel, delta);
            }
            ZoneKind::Tab(_) => {}
        }
    }

    /// Files-view wheel scroll by focus (used when no zone is under cursor).
    fn scroll_files_focus(&mut self, delta: isize) {
        match self.focus {
            Focus::List => self.step_list(delta, false),
            Focus::Tree => {
                self.refresh_tree_rows();
                self.tree_sel = sel_move(self.tree_sel, delta, self.tree_rows.len());
            }
            Focus::Preview | Focus::Inspector => {
                self.preview_scroll = scroll_move_u16(self.preview_scroll, delta);
            }
        }
    }

    /// Move the selection/scroll of a view-local panel by `delta` rows.
    fn scroll_panel(&mut self, panel: u8, delta: isize) {
        match self.view {
            View::Files => self.scroll_files_focus(delta),
            View::Agents => {
                self.agent_focus = (panel as usize).min(2);
                self.agent_nav(delta);
            }
            View::Tasks => {
                if panel == 0 {
                    self.tasks.proj_sel =
                        sel_move(self.tasks.proj_sel, delta, self.tasks.projects.len());
                } else {
                    let n = self.tasks.current().map(|(_, t)| t.len()).unwrap_or(0);
                    self.tasks.task_sel = sel_move(self.tasks.task_sel, delta, n);
                }
            }
            View::GitHub => {
                self.gh_sel = sel_move(self.gh_sel, delta, self.gh_rows.len());
            }
            View::Notes => {
                if panel == 0 {
                    self.note_sel = sel_move(self.note_sel, delta, self.note_rows().len());
                } else {
                    self.note_scroll = scroll_move_u16(self.note_scroll, delta);
                }
            }
            View::Tools => {
                self.tool_sel = sel_move(self.tool_sel, delta, self.tools.list().len());
            }
            View::Settings => {
                if panel == 0 {
                    self.setting_cat =
                        sel_move(self.setting_cat, delta, super::settings::SIDEBAR.len());
                }
            }
            View::Git => {
                if panel == 1 {
                    self.git_scroll = scroll_move(self.git_scroll, delta);
                }
            }
            View::Debug => {}
        }
    }

    /// Focus the view-local panel clicked.
    fn set_panel_focus(&mut self, panel: u8) {
        match self.view {
            View::Agents => self.agent_focus = (panel as usize).min(2),
            View::Tasks => self.task_focus = (panel as usize).min(1),
            View::Git => self.git_focus = (panel as usize).min(2),
            View::GitHub => self.gh_focus = (panel as usize).min(1),
            View::Notes => self.note_focus = (panel as usize).min(1),
            View::Tools => self.tool_focus = (panel as usize).min(2),
            View::Settings => self.setting_focus = (panel as usize).min(1),
            _ => {}
        }
    }

    /// Click row → move that panel's selection to `rel`.
    fn select_panel_row(&mut self, panel: u8, rel: usize) {
        match self.view {
            View::Tasks => {
                if panel == 0 {
                    let n = self.tasks.projects.len();
                    self.tasks.proj_sel = rel.min(n.saturating_sub(1));
                } else {
                    let n = self.tasks.current().map(|(_, t)| t.len()).unwrap_or(0);
                    self.tasks.task_sel = rel.min(n.saturating_sub(1));
                }
            }
            View::Git => match panel {
                0 => {
                    if let Some(t) = super::app::GitTab::ALL.get(rel) {
                        self.git_tab = *t;
                        self.on_git_tab_enter();
                    }
                }
                1 => match self.git_tab {
                    super::app::GitTab::Status | super::app::GitTab::Diff => {
                        let n = self.git_report.as_ref().map_or(0, |r| r.entries.len());
                        self.git_sel = rel.min(n.saturating_sub(1));
                    }
                    super::app::GitTab::Branch => {
                        self.git_branch_sel = rel.min(self.git_branches.len().saturating_sub(1));
                    }
                    super::app::GitTab::Log => {
                        self.git_log_sel = rel.min(self.git_log.len().saturating_sub(1));
                    }
                    super::app::GitTab::Stash => {
                        self.git_stash_sel = rel.min(self.git_stash.len().saturating_sub(1));
                    }
                    super::app::GitTab::Commit => {}
                },
                _ => {}
            },
            View::GitHub => {
                if panel == 1 {
                    self.gh_sel = rel.min(self.gh_rows.len().saturating_sub(1));
                }
            }
            View::Notes => {
                if panel == 0 {
                    self.note_sel = rel.min(self.note_rows().len().saturating_sub(1));
                }
            }
            View::Tools => {
                if panel == 1 {
                    let n = self.tools.list().len();
                    self.tool_sel = rel.min(n.saturating_sub(1));
                }
            }
            View::Settings if panel == 0 => {
                self.setting_cat = rel.min(super::settings::SIDEBAR.len().saturating_sub(1));
            }
            _ => {}
        }
    }
}

/// Selection index move: `delta` rows, clamped into `[0, len)`.
fn sel_move(sel: usize, delta: isize, len: usize) -> usize {
    let d = delta.unsigned_abs();
    if delta < 0 {
        sel.saturating_sub(d)
    } else {
        (sel + d).min(len.saturating_sub(1))
    }
}

/// Unclamped scroll move for `u16` offsets.
fn scroll_move_u16(scroll: u16, delta: isize) -> u16 {
    let d = delta.unsigned_abs() as u16;
    if delta < 0 {
        scroll.saturating_sub(d)
    } else {
        scroll + d
    }
}

/// Unclamped scroll move for `usize` offsets.
fn scroll_move(scroll: usize, delta: isize) -> usize {
    let d = delta.unsigned_abs();
    if delta < 0 {
        scroll.saturating_sub(d)
    } else {
        scroll + d
    }
}
