//! Agents tab rendering — sessions | chat | info columns.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::app::FilesTuiApp;
use super::theme::selection_bg;

impl FilesTuiApp {
    /// Draw the Agents tab — `[files|sessions] | chat | [info|tasks]`.
    /// `,`/`.` switch the left tab, `-`/`=` the right, `Tab` moves focus.
    pub(crate) fn render_agents(&mut self, area: Rect, frame: &mut Frame<'_>) {
        let h = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(30),
                Constraint::Min(0),
                Constraint::Length(32),
            ])
            .split(area);
        self.zones3(h[0], h[1], h[2], true);
        self.render_agent_left(h[0], frame);
        self.render_agent_chat(h[1], frame);
        self.render_agent_right(h[2], frame);
        self.render_agent_approval(area, frame);
    }

    /// Mini tab strip — `‹label›` items, active bold, focused underlined.
    fn side_tabs(
        &self,
        labels: &[&str],
        active: usize,
        focused: bool,
    ) -> ratatui::text::Line<'static> {
        let mut spans = vec![];
        for (i, label) in labels.iter().enumerate() {
            if i > 0 {
                spans.push(Span::styled(" │ ", self.theme.muted_style()));
            }
            let on = i == active;
            let mut st = if on {
                self.theme.primary_style().add_modifier(Modifier::BOLD)
            } else {
                self.theme.muted_style()
            };
            if on && focused {
                st = st.add_modifier(Modifier::UNDERLINED);
            }
            spans.push(Span::styled(format!(" {label} "), st));
        }
        Line::from(spans)
    }

    /// Left sidebar — tab strip + files or sessions body.
    fn render_agent_left(&self, area: Rect, frame: &mut Frame<'_>) {
        let v = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(0)])
            .split(area);
        let line = self.side_tabs(
            &["\u{f07b} Files", "\u{f06c} Sessions"],
            self.agent_left,
            self.agent_focus == 0,
        );
        Paragraph::new(line).render(v[0], frame.buffer_mut());
        if self.agent_left == 0 {
            self.render_agent_files(v[1], frame);
        } else {
            self.render_agent_sessions(v[1], frame);
        }
    }

    /// Right sidebar — tab strip + info or tasks body.
    fn render_agent_right(&self, area: Rect, frame: &mut Frame<'_>) {
        let v = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(0)])
            .split(area);
        let line = self.side_tabs(
            &["\u{f05a} Info", "\u{e85d} Tasks"],
            self.agent_right,
            self.agent_focus == 2,
        );
        Paragraph::new(line).render(v[0], frame.buffer_mut());
        if self.agent_right == 1 {
            self.render_agent_tasks(v[1], frame);
        } else {
            self.render_agent_info(v[1], frame);
        }
    }

    /// Files tab — flat cwd listing; Enter drops `@path` into the chat draft.
    fn render_agent_files(&self, area: Rect, frame: &mut Frame<'_>) {
        let name = self
            .uc
            .cwd()
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.uc.cwd().display().to_string());
        let block = Panel::new(&self.theme)
            .title(format!(
                " {name} · {} · Enter=@ · a=AI ",
                self.uc.visible().len()
            ))
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let visible = self.uc.visible();
        if visible.is_empty() {
            Paragraph::new("(empty)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
            return;
        }
        let sel_pos = visible
            .iter()
            .position(|(_, i)| *i == self.uc.selected_index());
        let lines: Vec<Line<'static>> = visible
            .iter()
            .enumerate()
            .map(|(pos, (entry, _))| {
                super::widgets::file_row_marked(
                    entry,
                    Some(pos) == sel_pos,
                    self.file_git.get(&entry.path),
                    self.marked.contains(&entry.path),
                    &self.theme,
                    inner.width,
                )
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines))
            .scroll((self.list_scroll as u16, 0))
            .render(inner, frame.buffer_mut());
    }

    /// Tasks tab — compact current-project task list for the sidebar.
    fn render_agent_tasks(&self, area: Rect, frame: &mut Frame<'_>) {
        let block = Panel::new(&self.theme)
            .title(" Tasks · t:new · space:cycle ")
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let Some((pname, tasks)) = self.tasks.current() else {
            Paragraph::new("(no project)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
            return;
        };
        let mut lines: Vec<Line<'static>> = vec![Line::styled(
            format!(" {pname}"),
            self.theme.primary_style().add_modifier(Modifier::BOLD),
        )];
        if tasks.is_empty() {
            lines.push(Line::styled(
                "  (no tasks — t to add)",
                self.theme.muted_style(),
            ));
        }
        for (i, t) in tasks.iter().enumerate() {
            let sel = i == self.tasks.task_sel;
            let (mark, color) = match t.status {
                crate::adapters::tasks::TaskStatus::Todo => ("○", self.theme.muted),
                crate::adapters::tasks::TaskStatus::Doing => ("◐", self.theme.warning),
                crate::adapters::tasks::TaskStatus::Done => ("●", self.theme.success),
            };
            let style = if sel {
                Style::new().bg(selection_bg())
            } else {
                self.theme.fg_style()
            };
            let title = if t.title.chars().count() > 26 {
                format!("{}…", t.title.chars().take(25).collect::<String>())
            } else {
                t.title.clone()
            };
            lines.push(Line::from(vec![
                Span::styled(format!("{mark} "), Style::new().fg(color)),
                Span::styled(title, style),
            ]));
        }
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }

    /// Modal for pending agent permission prompts (FIFO, one at a time).
    fn render_agent_approval(&self, area: Rect, frame: &mut Frame<'_>) {
        let Some(p) = self.agent_approvals.first() else {
            return;
        };
        use ratatui::widgets::Clear;
        let w = (area.width * 3 / 5).clamp(30, 72);
        let h = (p.options.len() as u16 + 6).clamp(7, area.height);
        let x = area.x + area.width.saturating_sub(w) / 2;
        let y = area.y + area.height.saturating_sub(h) / 2;
        let rect = Rect::new(x, y, w.min(area.width), h.min(area.height));
        Clear.render(rect, frame.buffer_mut());
        let block = Panel::new(&self.theme).title(" Approval ").into_block();
        let inner = block.inner(rect);
        block.render(rect, frame.buffer_mut());
        let mut lines = vec![
            Line::styled(p.title.clone(), self.theme.fg_style()),
            Line::raw(""),
        ];
        for (i, (_, name)) in p.options.iter().take(9).enumerate() {
            let key = if i == 9 {
                '0'
            } else {
                char::from(b'1' + i as u8)
            };
            lines.push(Line::from(vec![
                Span::styled(format!(" {key}) "), self.theme.primary_style()),
                Span::styled(name.clone(), self.theme.fg_style()),
            ]));
        }
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            "1-9/Enter select · Esc cancel",
            self.theme.muted_style(),
        ));
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }
}
