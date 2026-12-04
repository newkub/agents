//! Git tab rendering — Branch/Log detail panes + right info column.
//! Split from `git_render.rs`.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;

use super::app::{FilesTuiApp, GitTab};

impl FilesTuiApp {
    pub(crate) fn render_git_branch(&self, area: Rect, frame: &mut Frame<'_>) {
        let title = if self.git_branch_new {
            " Branch — new name ".to_string()
        } else {
            format!(" Branch — {} ", self.git_dir.display())
        };
        let block = self.git_panel(title);
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        if self.git_branch_new {
            Paragraph::new(Line::from(vec![
                Span::styled("new: ", self.theme.primary_style()),
                Span::raw(self.input.clone()),
                Span::styled("█", self.theme.primary_style()),
            ]))
            .render(inner, frame.buffer_mut());
            return;
        }
        if self.git_tag_new {
            Paragraph::new(Line::from(vec![
                Span::styled("tag: ", self.theme.primary_style()),
                Span::raw(self.input.clone()),
                Span::styled("█", self.theme.primary_style()),
            ]))
            .render(inner, frame.buffer_mut());
            return;
        }
        if !self.git_tags.is_empty() {
            let tags = format!(" tags: {} ", self.git_tags.join(", "));
            frame.buffer_mut().set_string(
                inner.x,
                inner.y + inner.height.saturating_sub(1),
                tags,
                Style::new().fg(self.theme.muted),
            );
        }
        let mut lines: Vec<Line<'static>> = self
            .git_branches
            .iter()
            .enumerate()
            .map(|(i, (name, head))| {
                let style = if *head {
                    self.theme.success_style().add_modifier(Modifier::BOLD)
                } else if i == self.git_branch_sel {
                    self.theme.primary_style()
                } else {
                    self.theme.fg_style()
                };
                Line::from(vec![
                    Span::styled(if *head { "● " } else { "  " }, style),
                    Span::styled(name.clone(), style),
                ])
            })
            .collect();
        if lines.is_empty() {
            lines.push(Line::styled(
                "(no branches / not a repo — R to retry)",
                Style::new().fg(self.theme.muted),
            ));
        }
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }

    pub(crate) fn render_git_log(&self, area: Rect, frame: &mut Frame<'_>) {
        let block = self.git_panel(format!(" Log — {} ", self.git_dir.display()));
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let mut lines: Vec<Line<'static>> = self
            .git_log
            .iter()
            .enumerate()
            .map(|(i, msg)| {
                let style = if i == self.git_log_sel {
                    self.theme.primary_style()
                } else {
                    self.theme.fg_style()
                };
                Line::styled(msg.clone(), style)
            })
            .collect();
        if lines.is_empty() {
            lines.push(Line::styled(
                "(no commits yet)",
                Style::new().fg(self.theme.muted),
            ));
        }
        Paragraph::new(ratatui::text::Text::from(lines))
            .scroll(((self.git_log_sel as u16).min(60000), 0))
            .render(inner, frame.buffer_mut());
    }

    /// Right info column — per-sub-tab summary.
    pub(crate) fn render_git_info(&self, area: Rect, frame: &mut Frame<'_>) {
        let block = self.git_panel(" info ".to_string());
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let mut lines: Vec<Line<'static>> = vec![];
        match self.git_tab {
            GitTab::Status => {
                if let Some(r) = &self.git_report {
                    push_kv(&mut lines, &self.theme, "branch", &r.branch);
                    push_kv(&mut lines, &self.theme, "ahead", &r.ahead.to_string());
                    push_kv(&mut lines, &self.theme, "behind", &r.behind.to_string());
                    let staged = r.entries.iter().filter(|e| e.is_staged()).count();
                    push_kv(&mut lines, &self.theme, "staged", &staged.to_string());
                    push_kv(
                        &mut lines,
                        &self.theme,
                        "unstaged",
                        &r.entries
                            .iter()
                            .filter(|e| !e.is_staged())
                            .count()
                            .to_string(),
                    );
                    lines.push(Line::raw(""));
                    if let Some(e) = r.entries.get(self.git_sel) {
                        push_kv(&mut lines, &self.theme, "file", &e.path);
                        push_kv(&mut lines, &self.theme, "status", &e.badge());
                    }
                } else {
                    lines.push(Line::styled(
                        "(no repo — R to retry)",
                        self.theme.muted_style(),
                    ));
                }
            }
            GitTab::Commit => {
                let staged = self
                    .git_report
                    .as_ref()
                    .map(|r| r.entries.iter().filter(|e| e.is_staged()).count())
                    .unwrap_or(0);
                push_kv(&mut lines, &self.theme, "staged", &staged.to_string());
                push_kv(
                    &mut lines,
                    &self.theme,
                    "branch",
                    &self.git_dir.display().to_string(),
                );
                lines.push(Line::raw(""));
                lines.push(Line::styled(
                    "space on status stages files\nEnter commits\nEsc cancels",
                    self.theme.muted_style(),
                ));
            }
            GitTab::Branch => {
                let current = self
                    .git_branches
                    .iter()
                    .find(|(_, h)| *h)
                    .map(|(n, _)| n.clone())
                    .unwrap_or_else(|| "?".into());
                push_kv(&mut lines, &self.theme, "current", &current);
                push_kv(
                    &mut lines,
                    &self.theme,
                    "branches",
                    &self.git_branches.len().to_string(),
                );
                push_kv(
                    &mut lines,
                    &self.theme,
                    "tags",
                    &self.git_tags.len().to_string(),
                );
                lines.push(Line::raw(""));
                lines.push(Line::styled(
                    "b new branch · t new tag\nEnter checkout · d delete",
                    self.theme.muted_style(),
                ));
            }
            GitTab::Log => {
                push_kv(
                    &mut lines,
                    &self.theme,
                    "commits",
                    &self.git_log.len().to_string(),
                );
                if let Some(msg) = self.git_log.get(self.git_log_sel) {
                    lines.push(Line::raw(""));
                    lines.push(Line::styled(msg.clone(), self.theme.fg_style()));
                }
            }
            GitTab::Diff => {
                push_kv(
                    &mut lines,
                    &self.theme,
                    "dir",
                    &self.git_dir.display().to_string(),
                );
                lines.push(Line::raw(""));
                lines.push(Line::styled(
                    "select a file on status\nthen open diff here",
                    self.theme.muted_style(),
                ));
            }
            GitTab::Stash => {
                push_kv(
                    &mut lines,
                    &self.theme,
                    "dir",
                    &self.git_dir.display().to_string(),
                );
                lines.push(Line::raw(""));
                lines.push(Line::styled(
                    "s stash · S pop · x drop",
                    self.theme.muted_style(),
                ));
            }
        }
        Paragraph::new(ratatui::text::Text::from(lines))
            .wrap(ratatui::widgets::Wrap { trim: false })
            .render(inner, frame.buffer_mut());
    }
}

fn push_kv(lines: &mut Vec<Line<'static>>, theme: &ratatui_ui::Theme, k: &str, v: &str) {
    lines.push(Line::from(vec![
        Span::styled(format!("{k}: "), theme.muted_style()),
        Span::styled(v.to_string(), theme.fg_style()),
    ]));
}
