//! GitHub tab rendering — sub-tab strip, info strip, row list.
//! Split from `github.rs`.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;

use super::app::FilesTuiApp;
use super::github::GhTab;
use super::theme::selection_bg;

impl FilesTuiApp {
    /// Draw the GitHub tab.
    pub(crate) fn render_gh(&mut self, area: Rect, frame: &mut Frame<'_>) {
        let v = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Min(0),
                Constraint::Length(1),
            ])
            .split(area);
        self.zones2(v[0], v[1]);
        // sub-tab strip
        let tabs = [
            " prs ",
            " issues ",
            " notifs ",
            " actions ",
            " releases ",
            " commits ",
            " repo ",
        ];
        let mut spans = vec![];
        for (i, t) in tabs.iter().enumerate() {
            let active = GhTab::ALL[i] == self.gh_tab;
            if i > 0 {
                spans.push(Span::styled("│", self.theme.muted_style()));
            }
            spans.push(Span::styled(
                *t,
                if active {
                    self.theme.primary_style().add_modifier(Modifier::BOLD)
                } else {
                    self.theme.muted_style()
                },
            ));
        }
        Paragraph::new(Line::from(spans)).render(v[0], frame.buffer_mut());

        // info strip
        let info = if self.gh.authed() {
            format!(
                " {} · {} · {} rows · Enter: open · R: refresh · 1/2/3: tabs ",
                self.gh.repo_name().unwrap_or_else(|| "(no repo)".into()),
                self.gh.status(),
                self.gh_rows.len()
            )
        } else {
            format!(" {} — {} ", self.gh.status(), "R: retry")
        };
        Paragraph::new(Line::styled(info, self.theme.muted_style()))
            .render(v[2], frame.buffer_mut());

        let block = ratatui_ui::Panel::new(&self.theme)
            .title(match self.gh_tab {
                GhTab::Prs => " Pull Requests ",
                GhTab::Issues => " Issues ",
                GhTab::Notifs => " Notifications ",
                GhTab::Actions => " Actions ",
                GhTab::Releases => " Releases ",
                GhTab::Commits => " Commits ",
                GhTab::Repo => " Repo ",
            })
            .into_block();
        let inner = block.inner(v[1]);
        block.render(v[1], frame.buffer_mut());
        let lines: Vec<Line<'static>> = self
            .gh_rows
            .iter()
            .enumerate()
            .map(|(i, (num, title, author, labels))| {
                let sel = i == self.gh_sel;
                let style = if sel {
                    Style::new().bg(selection_bg())
                } else {
                    self.theme.fg_style()
                };
                let mut spans = vec![Span::styled(
                    format!("#{num:<5} "),
                    self.theme.primary_style(),
                )];
                spans.push(Span::styled(title.clone(), style));
                if !author.is_empty() {
                    spans.push(Span::styled(
                        format!("  {author}"),
                        self.theme.muted_style(),
                    ));
                }
                if !labels.is_empty() {
                    spans.push(Span::styled(format!("  {labels}"), self.theme.info_style()));
                }
                Line::from(spans)
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }
}
