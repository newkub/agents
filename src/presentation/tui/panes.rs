//! Pane bodies — sidebar (tree + list), preview center, inspector right.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::app::{FilesTuiApp, Focus, View};
use super::widgets;

impl FilesTuiApp {
    /// Split `area` into panes and render each body.
    ///
    /// Layout: `[sidebar | preview | inspector]` — the file list merged
    /// into the left sidebar under the tree (per UX request).
    pub(crate) fn render_body(&mut self, area: Rect, frame: &mut Frame<'_>) {
        match self.view {
            View::Git => {
                self.render_git(area, frame);
                return;
            }
            View::Agents => {
                self.render_agents(area, frame);
                return;
            }
            View::Tasks => {
                self.render_tasks(area, frame);
                return;
            }
            View::GitHub => {
                self.render_gh(area, frame);
                return;
            }
            View::Notes => {
                self.render_notes(area, frame);
                return;
            }
            View::Tools => {
                self.render_tools(area, frame);
                return;
            }
            View::Settings => {
                self.render_settings(area, frame);
                return;
            }
            View::Debug => {
                self.render_settings(area, frame);
                return;
            }
            View::Files => {}
        }
        let wide = area.width >= 120;
        let mid = area.width >= 80;
        let h = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(if wide {
                vec![
                    Constraint::Length(32),
                    Constraint::Min(0),
                    Constraint::Length(36),
                ]
            } else if mid {
                vec![Constraint::Length(32), Constraint::Min(0)]
            } else {
                vec![Constraint::Min(0)]
            })
            .split(area);

        let mut col = 0;
        if mid {
            self.render_sidebar(h[col], frame);
            self.panes.tree = Some(h[col]);
            self.panes.list = Some(h[col]);
            col += 1;
        } else {
            self.panes.tree = None;
            self.render_list(h[col], frame);
            self.panes.list = Some(h[col]);
            col += 1;
        }
        self.render_preview(h[col], frame);
        self.panes.preview = Some(h[col]);
        col += 1;
        if wide {
            self.render_inspector(h[col], frame);
        }
        self.page = self
            .panes
            .list
            .map(|r| (r.height / 2).saturating_sub(2) as usize)
            .unwrap_or(10)
            .max(1);
    }

    /// Left sidebar — file list only (accordion tree via `e`).
    fn render_sidebar(&mut self, area: Rect, frame: &mut Frame<'_>) {
        self.render_list(area, frame);
    }

    fn render_list(&mut self, area: Rect, frame: &mut Frame<'_>) {
        if self.accordion {
            self.render_tree(area, frame);
            return;
        }
        let focused = self.focus == Focus::List;
        let visible = self.uc.visible();
        let total = self.uc.entries().len();
        let dot = if focused { "●" } else { "" };
        let title = if self.uc.filter().is_empty() {
            let name = self
                .uc
                .cwd()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| self.uc.cwd().display().to_string());
            let git = if self.git_branch.is_empty() {
                String::new()
            } else {
                format!("  ⎇{} ±{}", self.git_branch, self.git_changes)
            };
            format!(
                " {name} — {} items{git} {}{dot}",
                visible.len(),
                if self.accordion { "[acc] " } else { "" }
            )
        } else {
            format!(
                " filter: {} — {}/{} {dot}",
                self.uc.filter(),
                visible.len(),
                total
            )
        };
        let block = Panel::new(&self.theme)
            .title(title)
            .highlight(focused, &self.theme)
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        self.page = inner.height as usize;

        // `/` search bar pinned to the top of the file panel
        if self.mode == super::state::Mode::Filter {
            let bar = Rect::new(inner.x, inner.y, inner.width, 1);
            let line = Line::from(vec![
                Span::styled("/ ", self.theme.primary_style()),
                Span::styled(self.input.clone(), self.theme.fg_style()),
                Span::styled("█", self.theme.primary_style()),
            ]);
            Paragraph::new(line).render(bar, frame.buffer_mut());
        }

        if visible.is_empty() {
            Paragraph::new("(empty directory)")
                .style(ratatui::style::Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
            return;
        }

        let selected_idx = self.uc.selected_index();
        let sel_pos = visible.iter().position(|(_, i)| *i == selected_idx);
        let lines: Vec<Line<'static>> = visible
            .iter()
            .enumerate()
            .map(|(pos, (entry, _))| {
                widgets::file_row_marked(
                    entry,
                    Some(pos) == sel_pos,
                    self.file_git.get(&entry.path),
                    self.marked.contains(&entry.path),
                    &self.theme,
                    inner.width,
                )
            })
            .collect();
        Paragraph::new(Text::from(lines))
            .scroll((self.list_scroll as u16, 0))
            .render(inner, frame.buffer_mut());
    }
}
