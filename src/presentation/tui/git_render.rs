//! Git tab rendering — sub-tab bar + Status/Commit views.
//! Branch/Log/Info panes live in `git_render_detail.rs`.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use crate::domain::git::GitFileStatus;

use super::app::{FilesTuiApp, GitTab};

const TABS: &[(&str, GitTab)] = &[
    ("status", GitTab::Status),
    ("commit", GitTab::Commit),
    ("branch", GitTab::Branch),
    ("log", GitTab::Log),
    ("diff", GitTab::Diff),
    ("stash", GitTab::Stash),
];

impl FilesTuiApp {
    pub(crate) fn render_git(&mut self, area: Rect, frame: &mut Frame<'_>) {
        // 3 columns: sub-tabs | content | info.
        let h = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Horizontal)
            .constraints([
                ratatui::layout::Constraint::Length(13),
                ratatui::layout::Constraint::Min(0),
                ratatui::layout::Constraint::Length(30),
            ])
            .split(area);
        self.zones3(h[0], h[1], h[2], true);
        self.render_git_tabs(h[0], frame);
        match self.git_tab {
            GitTab::Status => self.render_git_status(h[1], frame),
            GitTab::Commit => self.render_git_commit(h[1], frame),
            GitTab::Branch => self.render_git_branch(h[1], frame),
            GitTab::Log => self.render_git_log(h[1], frame),
            GitTab::Diff => self.render_git_diff(h[1], frame),
            GitTab::Stash => self.render_git_stash(h[1], frame),
        }
        self.render_git_info(h[2], frame);
    }

    fn render_git_tabs(&self, area: Rect, frame: &mut Frame<'_>) {
        let mut spans = vec![];
        for (i, (label, tab)) in TABS.iter().enumerate() {
            let active = *tab == self.git_tab;
            if i > 0 {
                spans.push(Span::styled(" │ ", self.theme.muted_style()));
            }
            spans.push(Span::styled(
                format!(" {label} "),
                if active {
                    self.theme.primary_style().add_modifier(Modifier::BOLD)
                } else {
                    self.theme.muted_style()
                },
            ));
        }
        spans.push(Span::styled("   1-4 switch", self.theme.muted_style()));
        Paragraph::new(Line::from(spans)).render(area, frame.buffer_mut());
    }

    pub(crate) fn git_panel<'a>(&self, title: String) -> ratatui::widgets::Block<'a> {
        Panel::new(&self.theme).title(title).into_block()
    }

    fn render_git_status(&self, area: Rect, frame: &mut Frame<'_>) {
        let (title, lines) = match &self.git_report {
            Some(report) => {
                let title = format!(
                    " {} {}{} · {} change(s) ",
                    report.branch,
                    if report.ahead > 0 {
                        format!("↑{} ", report.ahead)
                    } else {
                        String::new()
                    },
                    if report.behind > 0 {
                        format!("↓{}", report.behind)
                    } else {
                        String::new()
                    },
                    report.entries.len()
                );
                let lines: Vec<Line<'static>> = report
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, e)| git_row(e, i == self.git_sel, &self.theme))
                    .collect();
                (title, lines)
            }
            None => {
                let msg = if self.git_error.is_empty() {
                    "(no git repo here — press R to retry)".to_string()
                } else {
                    format!("(git error: {} — R retry)", self.git_error)
                };
                (
                    " not a repository ".to_string(),
                    vec![Line::styled(msg, Style::new().fg(self.theme.muted))],
                )
            }
        };
        let block = self.git_panel(title);
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        Paragraph::new(ratatui::text::Text::from(lines))
            .scroll(((self.git_scroll as u16).min(60000), 0))
            .render(inner, frame.buffer_mut());
        if self
            .git_report
            .as_ref()
            .is_some_and(|r| r.entries.is_empty())
        {
            Paragraph::new("(clean working tree)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
        }
    }

    fn render_git_commit(&self, area: Rect, frame: &mut Frame<'_>) {
        let staged = self
            .git_report
            .as_ref()
            .map(|r| r.entries.iter().filter(|e| e.is_staged()).count())
            .unwrap_or(0);
        let title = format!(" Commit — {staged} staged file(s) ");
        let block = self.git_panel(title);
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let mut lines = vec![];
        if let Some(report) = &self.git_report {
            for e in report.entries.iter().filter(|e| e.is_staged()).take(20) {
                lines.push(Line::from(vec![
                    Span::styled(e.badge(), self.theme.success_style()),
                    Span::raw(format!(" {}", e.path)),
                ]));
            }
            if staged == 0 {
                lines.push(Line::styled(
                    "(nothing staged — space on status tab)",
                    self.theme.muted_style(),
                ));
            }
        }
        lines.push(Line::raw(""));
        lines.push(Line::from(vec![
            Span::styled("commit: ", self.theme.primary_style()),
            Span::raw(self.input.clone()),
            Span::styled("█", self.theme.primary_style()),
        ]));
        lines.push(Line::styled(
            "type message · Enter commit · Esc back",
            self.theme.muted_style(),
        ));
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }
}

fn git_row(entry: &GitFileStatus, selected: bool, theme: &ratatui_ui::Theme) -> Line<'static> {
    let badge = entry.badge();
    let badge_style = if entry.x == '?' || entry.y == '?' {
        theme.info_style()
    } else if entry.is_staged() {
        theme.success_style()
    } else {
        theme.warning_style()
    };
    let mut spans = vec![
        Span::styled(format!("{badge} "), badge_style),
        Span::styled(
            entry.path.clone(),
            if selected {
                Style::new().bg(super::theme::selection_bg())
            } else {
                theme.fg_style()
            },
        ),
    ];
    if let Some(orig) = &entry.orig_path {
        spans.push(Span::styled(format!("  ← {orig}"), theme.muted_style()));
    }
    if selected {
        for span in &mut spans {
            span.style = span.style.bg(super::theme::selection_bg());
        }
    }
    Line::from(spans)
}
