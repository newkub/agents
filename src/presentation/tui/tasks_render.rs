//! Tasks tab — rendering: project sidebar, list, kanban board.
//! Split from `tasks.rs`.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use crate::adapters::tasks::TaskStatus;

use super::app::FilesTuiApp;
use super::theme::selection_bg;

impl FilesTuiApp {
    /// Draw the Tasks tab — project sidebar | board.
    pub(crate) fn render_tasks(&mut self, area: Rect, frame: &mut Frame<'_>) {
        let h = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(22), Constraint::Min(0)])
            .split(area);
        self.zones2(h[0], h[1]);
        self.render_task_projects(h[0], frame);
        if self.tasks.kanban {
            self.render_task_kanban(h[1], frame);
        } else {
            self.render_task_list(h[1], frame);
        }
    }

    fn render_task_projects(&self, area: Rect, frame: &mut Frame<'_>) {
        let block = Panel::new(&self.theme).title(" Projects ").into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let lines: Vec<Line<'static>> = self
            .tasks
            .dirs
            .iter()
            .enumerate()
            .map(|(i, (name, _path))| {
                let sel = i == self.tasks.proj_sel;
                let count = self.tasks.projects.get(name).map_or(0, Vec::len);
                let style = if sel {
                    Style::new().bg(selection_bg()).add_modifier(Modifier::BOLD)
                } else {
                    self.theme.fg_style()
                };
                Line::from(vec![
                    Span::styled(if sel { "● " } else { "  " }, self.theme.primary_style()),
                    Span::styled(
                        format!("{}{} ", if *name == "_global" { "◉ " } else { "" }, name),
                        style,
                    ),
                    Span::styled(format!("({count})"), self.theme.muted_style()),
                ])
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }

    fn render_task_list(&self, area: Rect, frame: &mut Frame<'_>) {
        let name = self
            .tasks
            .dirs
            .get(self.tasks.proj_sel)
            .map(|(n, _)| n.clone())
            .unwrap_or_else(|| "—".into());
        let block = Panel::new(&self.theme)
            .title(format!(" {name} · v:kanban · n:new · x:cycle "))
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let Some((_, tasks)) = self.tasks.current() else {
            Paragraph::new("(no project — open a .git dir)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
            return;
        };
        if tasks.is_empty() {
            Paragraph::new("(no tasks — n to add)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
            return;
        }
        let lines: Vec<Line<'static>> = tasks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let sel = i == self.tasks.task_sel;
                let (mark, color) = match t.status {
                    TaskStatus::Todo => ("○", self.theme.muted),
                    TaskStatus::Doing => ("◐", self.theme.warning),
                    TaskStatus::Done => ("●", self.theme.success),
                };
                let style = if sel {
                    Style::new().bg(selection_bg())
                } else {
                    self.theme.fg_style()
                };
                Line::from(vec![
                    Span::styled(format!("{mark} "), Style::new().fg(color)),
                    Span::styled(
                        if t.status == TaskStatus::Done {
                            format!("{}\n", t.title)
                        } else {
                            let due = if t.due.is_empty() {
                                String::new()
                            } else {
                                let overdue = t.status != TaskStatus::Done
                                    && t.due < chrono::Local::now().format("%Y-%m-%d").to_string();
                                format!("  {}{}", if overdue { "⚠ " } else { "📅 " }, t.due)
                            };
                            format!(
                                "{}{}{}",
                                [" ", "◆", "▲"][t.priority.min(2) as usize],
                                t.title,
                                due
                            )
                        },
                        style,
                    ),
                    Span::styled(format!("  {}", t.status.label()), self.theme.muted_style()),
                ])
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
        if self.mode == super::app::Mode::TaskNew {
            Paragraph::new(Line::from(vec![
                Span::styled("new: ", self.theme.primary_style()),
                Span::raw(self.input.clone()),
                Span::styled("█", self.theme.primary_style()),
            ]))
            .render(inner, frame.buffer_mut());
        }
    }

    fn render_task_kanban(&self, area: Rect, frame: &mut Frame<'_>) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(33),
                Constraint::Percentage(34),
                Constraint::Percentage(33),
            ])
            .split(area);
        for (i, status) in [TaskStatus::Todo, TaskStatus::Doing, TaskStatus::Done]
            .iter()
            .enumerate()
        {
            let block = Panel::new(&self.theme)
                .title(format!(" {} ", status.label()))
                .into_block();
            let inner = block.inner(cols[i]);
            block.render(cols[i], frame.buffer_mut());
            let Some((_, tasks)) = self.tasks.current() else {
                continue;
            };
            let lines: Vec<Line<'static>> = tasks
                .iter()
                .filter(|t| t.status == *status)
                .map(|t| Line::styled(format!("• {}", t.title), self.theme.fg_style()))
                .collect();
            Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
        }
    }
}
