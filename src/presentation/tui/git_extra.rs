//! Git Diff + Stash sub-tab rendering.

use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::app::FilesTuiApp;
use super::theme::selection_bg;

impl FilesTuiApp {
    /// Diff view — colored `+`/`-`/`@@` lines, scoped or full.
    pub(crate) fn render_git_diff(&self, area: Rect, frame: &mut Frame<'_>) {
        let scope = if self.git_diff_all {
            "all changes".to_string()
        } else {
            self.git_report
                .as_ref()
                .and_then(|r| r.entries.get(self.git_sel))
                .map(|e| e.path.clone())
                .unwrap_or_else(|| "(no selection)".into())
        };
        let block = Panel::new(&self.theme)
            .title(format!(" Diff — {scope} · a: all "))
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        if self.git_diff.is_empty() {
            Paragraph::new("(no diff)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
            return;
        }
        let lines: Vec<Line<'static>> = self
            .git_diff
            .lines()
            .take(2000)
            .map(|l| {
                let (style, text) = if l.starts_with("+++") || l.starts_with("---") {
                    (self.theme.primary_style(), l.to_string())
                } else if l.starts_with("@@") {
                    (
                        self.theme.info_style().add_modifier(Modifier::BOLD),
                        l.to_string(),
                    )
                } else if l.starts_with('+') {
                    (Style::new().fg(Color::Rgb(0x57, 0xab, 0x5a)), l.to_string())
                } else if l.starts_with('-') {
                    (Style::new().fg(Color::Rgb(0xe5, 0x53, 0x4b)), l.to_string())
                } else {
                    (self.theme.fg_style(), l.to_string())
                };
                Line::styled(text, style)
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }

    /// Stash list — entries with selection, push/pop/drop hints.
    pub(crate) fn render_git_stash(&self, area: Rect, frame: &mut Frame<'_>) {
        let block = Panel::new(&self.theme)
            .title(format!(" Stash — {} ", self.git_dir.display()))
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        if self.git_stash.is_empty() {
            Paragraph::new("(no stashes — s to push)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
            return;
        }
        let lines: Vec<Line<'static>> = self
            .git_stash
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let sel = i == self.git_stash_sel;
                let style = if sel {
                    Style::new().bg(selection_bg())
                } else {
                    self.theme.fg_style()
                };
                Line::styled(s.clone(), style)
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
        let hint = Line::from(vec![
            Span::styled("s:push  p:pop  d:drop", self.theme.muted_style()),
            Span::styled("   stash: ", self.theme.primary_style()),
            Span::raw(self.input.clone()),
        ]);
        Paragraph::new(hint).render(inner, frame.buffer_mut());
    }
}
