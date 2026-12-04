//! Pickers — `Ctrl+P` in Agents (`Mode::FilePick`) fuzzy-picks a file into
//! the chat draft as `@path`; `#` in chat (`Mode::TaskPick`) browses the
//! task board and inserts `#title` or cycles status.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::app::{FilesTuiApp, Mode};
use super::theme::selection_bg;
use crate::adapters::tasks::TaskStatus;
use crate::domain::models::FileEntry;

impl FilesTuiApp {
    /// cwd files filtered by the picker query (name substring, case-insensitive).
    fn pick_files(&self) -> Vec<FileEntry> {
        let q = self.input.to_lowercase();
        self.uc
            .visible()
            .iter()
            .map(|(e, _)| (*e).clone())
            .filter(|e| q.is_empty() || e.name.to_lowercase().contains(&q))
            .take(200)
            .collect()
    }

    /// `Ctrl+P` in Agents — file picker for `@`-mentions.
    pub(crate) fn file_pick_key(&mut self, key: KeyEvent) {
        let n = self.pick_files().len();
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.input.clear();
            }
            KeyCode::Enter => {
                let files = self.pick_files();
                let Some(e) = files.get(self.pick_sel.min(n.saturating_sub(1))).cloned() else {
                    return;
                };
                let rel = e
                    .path
                    .strip_prefix(self.uc.cwd())
                    .unwrap_or(&e.path)
                    .to_string_lossy()
                    .replace('\\', "/");
                self.input = format!("@{rel} ");
                self.mode = Mode::AgentChat;
                self.agent_hist_sel = None;
                self.agent_suggest.clear();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.pick_sel = self.pick_sel.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.pick_sel = (self.pick_sel + 1).min(n.saturating_sub(1));
            }
            KeyCode::Backspace => {
                self.input.pop();
                self.pick_sel = 0;
            }
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                self.input.push(c);
                self.pick_sel = 0;
            }
            _ => {}
        }
    }

    /// `#` in AgentChat — interactive task browser.
    pub(crate) fn task_pick_key(&mut self, key: KeyEvent) {
        let n = self.tasks.current().map(|(_, t)| t.len()).unwrap_or(0);
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::AgentChat;
                self.taskpick_sel = 0;
            }
            KeyCode::Enter => {
                if let Some((_, tasks)) = self.tasks.current() {
                    if let Some(t) = tasks.get(self.taskpick_sel) {
                        let title = t.title.clone();
                        self.input = format!("#{title} ");
                        self.mode = Mode::AgentChat;
                        self.taskpick_sel = 0;
                    }
                }
            }
            KeyCode::Char('x') | KeyCode::Char(' ') => self.tasks.cycle_status(),
            KeyCode::Up | KeyCode::Char('k') => {
                self.taskpick_sel = self.taskpick_sel.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.taskpick_sel = (self.taskpick_sel + 1).min(n.saturating_sub(1));
            }
            _ => {}
        }
    }

    /// Open the `#` task browser from chat input.
    pub(crate) fn open_task_pick(&mut self) {
        self.mode = Mode::TaskPick;
        self.taskpick_sel = 0;
    }

    /// File picker modal — query line + filtered file rows.
    pub(crate) fn render_file_pick(&self, area: Rect, frame: &mut Frame<'_>) {
        let w = (area.width * 3 / 5).clamp(50, 90);
        let h = (self.pick_files().len() as u16 + 5)
            .min(20)
            .min(area.height);
        let x = area.x + area.width.saturating_sub(w) / 2;
        let y = area.y + area.height.saturating_sub(h) / 2;
        let rect = Rect::new(x, y, w, h);
        Clear.render(rect, frame.buffer_mut());
        let block = Panel::new(&self.theme)
            .title(" Pick file — type filter · Enter=@path · Esc close ")
            .into_block();
        let inner = block.inner(rect);
        block.render(rect, frame.buffer_mut());
        let v = ratatui::layout::Layout::default()
            .direction(ratatui::layout::Direction::Vertical)
            .constraints([
                ratatui::layout::Constraint::Length(1),
                ratatui::layout::Constraint::Min(0),
            ])
            .split(inner);
        Paragraph::new(Line::from(vec![
            Span::styled("> ", self.theme.primary_style()),
            Span::raw(self.input.clone()),
            Span::styled("█", self.theme.primary_style()),
        ]))
        .render(v[0], frame.buffer_mut());
        let files = self.pick_files();
        let lines: Vec<Line<'static>> = files
            .iter()
            .take(v[1].height as usize)
            .enumerate()
            .map(|(i, e)| {
                let sel = i == self.pick_sel;
                let style = if sel {
                    Style::new().bg(selection_bg())
                } else {
                    self.theme.fg_style()
                };
                let rel = e
                    .path
                    .strip_prefix(self.uc.cwd())
                    .unwrap_or(&e.path)
                    .to_string_lossy()
                    .replace('\\', "/");
                Line::styled(format!(" {rel}"), style)
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(v[1], frame.buffer_mut());
    }

    /// Task browser modal — project tasks with status cycling.
    pub(crate) fn render_task_pick(&self, area: Rect, frame: &mut Frame<'_>) {
        let Some((pname, tasks)) = self.tasks.current() else {
            return;
        };
        let w = (area.width / 2).clamp(40, 70);
        let h = (tasks.len() as u16 + 5).min(20).min(area.height);
        let x = area.x + area.width.saturating_sub(w) / 2;
        let y = area.y + area.height.saturating_sub(h) / 2;
        let rect = Rect::new(x, y, w, h);
        Clear.render(rect, frame.buffer_mut());
        let block = Panel::new(&self.theme)
            .title(format!(
                " Tasks — {pname} · Enter=#title · x:cycle · Esc close "
            ))
            .into_block();
        let inner = block.inner(rect);
        block.render(rect, frame.buffer_mut());
        let lines: Vec<Line<'static>> = tasks
            .iter()
            .take(inner.height as usize)
            .enumerate()
            .map(|(i, t)| {
                let sel = i == self.taskpick_sel;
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
                    Span::styled(t.title.clone(), style),
                    Span::styled(format!("  {}", t.status.label()), self.theme.muted_style()),
                ])
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }
}
