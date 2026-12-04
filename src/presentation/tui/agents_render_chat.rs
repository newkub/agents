//! Agents tab rendering — Sessions/Chat/Info panes. Split from `agents_render.rs`.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::app::FilesTuiApp;
use super::theme::selection_bg;

impl FilesTuiApp {
    pub(crate) fn render_agent_sessions(&self, area: Rect, frame: &mut Frame<'_>) {
        let block = Panel::new(&self.theme).title(" Sessions ").into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let busy = self.agent_rx.is_some();
        let lines: Vec<Line<'static>> = self
            .agents
            .sessions()
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let sel = i == self.agents.sel();
                let style = if sel {
                    Style::new().bg(selection_bg()).add_modifier(Modifier::BOLD)
                } else {
                    self.theme.fg_style()
                };
                // ● = reply in flight on the active session, ○ = idle.
                let dot = if sel {
                    if busy {
                        "● "
                    } else {
                        "○ "
                    }
                } else {
                    "  "
                };
                Line::styled(format!("{dot}{} {} msg(s)", s.name, s.log.len()), style)
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }

    pub(crate) fn render_agent_chat(&self, area: Rect, frame: &mut Frame<'_>) {
        let name = self
            .agents
            .active()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "—".into());
        let busy = if self.agent_rx.is_some() {
            " · sending…"
        } else {
            ""
        };
        let block = Panel::new(&self.theme)
            .title(format!(" {name}{busy} · i: message "))
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let Some(sess) = self.agents.active() else {
            Paragraph::new("(no session — n to create)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
            return;
        };
        let mut lines: Vec<Line<'static>> = sess
            .log
            .iter()
            .map(|m| {
                let (prefix, style) = match m.role.as_str() {
                    "user" => ("> ", self.theme.primary_style()),
                    "tool" => ("⚙ ", self.theme.muted_style()),
                    _ => ("◆ ", self.theme.info_style()),
                };
                let text_style = if m.role == "tool" {
                    self.theme.muted_style()
                } else {
                    self.theme.fg_style()
                };
                Line::from(vec![
                    Span::styled(prefix, style),
                    Span::styled(m.text.clone(), text_style),
                ])
            })
            .collect();
        if lines.is_empty() {
            lines.push(Line::styled(
                "(no messages — i to chat, /help for commands)",
                self.theme.muted_style(),
            ));
        }
        Paragraph::new(ratatui::text::Text::from(lines))
            .scroll(((sess.log.len() as u16).saturating_sub(inner.height), 0))
            .render(inner, frame.buffer_mut());
        if self.mode == super::app::Mode::AgentChat {
            Paragraph::new(Line::from(vec![
                Span::styled("msg: ", self.theme.primary_style()),
                Span::raw(self.input.clone()),
                Span::styled("█", self.theme.primary_style()),
            ]))
            .render(inner, frame.buffer_mut());
            if !self.agent_suggest.is_empty() {
                let sug: Vec<Line<'static>> = self
                    .agent_suggest
                    .iter()
                    .map(|s| Line::styled(format!("  {s}"), self.theme.info_style()))
                    .collect();
                let area = Rect {
                    y: inner.y + inner.height.saturating_sub(sug.len() as u16 + 1),
                    height: (sug.len() as u16 + 1).min(inner.height),
                    ..inner
                };
                Paragraph::new(ratatui::text::Text::from(sug)).render(area, frame.buffer_mut());
            }
        }
    }

    pub(crate) fn render_agent_info(&self, area: Rect, frame: &mut Frame<'_>) {
        let block = Panel::new(&self.theme).title(" Info ").into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let mut lines = vec![
            Line::styled("backend", self.theme.muted_style()),
            Line::styled("  zeroclaw agent", self.theme.fg_style()),
            Line::raw(""),
            Line::styled("config", self.theme.muted_style()),
            Line::styled("  .tui/agents.json", self.theme.fg_style()),
            Line::styled("  .tui.toml [agents]", self.theme.fg_style()),
            Line::raw(""),
            Line::styled("status", self.theme.muted_style()),
            Line::styled(self.agents.status.clone(), self.theme.info_style()),
        ];
        if let Some(s) = self.agents.active() {
            lines.push(Line::raw(""));
            lines.push(Line::styled("session", self.theme.muted_style()));
            lines.push(Line::styled(format!("  {}", s.name), self.theme.fg_style()));
            lines.push(Line::styled(
                format!("  {}", s.dir.display()),
                self.theme.muted_style(),
            ));
            lines.push(Line::styled(
                format!("  {} messages", s.log.len()),
                self.theme.muted_style(),
            ));
        }
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }
}
