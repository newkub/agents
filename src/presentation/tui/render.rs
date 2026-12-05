//! Frame rendering for the agents TUI.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Paragraph, Widget, Wrap};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::app::{AgentsApp, Mode};
use super::theme::selection_bg;

impl AgentsApp {
    /// Draw the whole frame.
    pub fn render(&mut self, frame: &mut Frame<'_>) {
        let area = frame.area();
        frame.render_widget(
            Paragraph::new("").style(Style::new().bg(self.theme.bg)),
            area,
        );

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(0), Constraint::Length(1)])
            .split(area);

        self.render_header(rows[0], frame);
        self.render_body(rows[1], frame);
        self.render_footer(rows[2], frame);

        if !self.approvals.is_empty() {
            self.render_approval(frame);
        }
    }

    /// `cli-agents — <session> · <status>` title line.
    fn render_header(&self, area: Rect, frame: &mut Frame<'_>) {
        let sess = self
            .uc
            .active()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "—".into());
        let busy = if self.uc.busy() { " · sending…" } else { "" };
        let line = Line::from(vec![
            Span::styled(
                format!(" cli-agents · {sess}{busy} "),
                self.theme.primary_style(),
            ),
            Span::styled(
                format!(" {} ", self.data_dir.display()),
                self.theme.muted_style(),
            ),
        ]);
        Paragraph::new(line).render(area, frame.buffer_mut());
    }

    /// Sessions list | chat + input.
    fn render_body(&mut self, area: Rect, frame: &mut Frame<'_>) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(26), Constraint::Min(0)])
            .split(area);

        self.render_sessions(cols[0], frame);

        let right = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(3)])
            .split(cols[1]);
        self.render_chat(right[0], frame);
        self.render_input(right[1], frame);
    }

    /// Left panel — session list.
    fn render_sessions(&self, area: Rect, frame: &mut Frame<'_>) {
        let block = Panel::new(&self.theme)
            .title(format!(" Sessions ({}) ", self.uc.len()))
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let busy = self.uc.busy();
        let lines: Vec<Line<'static>> = self
            .uc
            .sessions()
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let sel = i == self.uc.sel();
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
                Line::styled(format!("{dot}{} · {} msg(s)", s.name, s.log.len()), style)
            })
            .collect();
        Paragraph::new(Text::from(lines)).render(inner, frame.buffer_mut());
    }

    /// Right top — chat log, auto-scrolled to the tail.
    fn render_chat(&self, area: Rect, frame: &mut Frame<'_>) {
        let name = self
            .uc
            .active()
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "—".into());
        let block = Panel::new(&self.theme)
            .title(format!(" {name} · Tab switch · PgUp/PgDn scroll · x cancel "))
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let Some(sess) = self.uc.active() else {
            Paragraph::new("(no session — n to create)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
            return;
        };
        // Flatten messages into wrapped lines; track total height so we
        // can scroll `chat_up` lines up from the bottom.
        let mut lines: Vec<Line<'static>> = vec![];
        for m in &sess.log {
            let (prefix, pstyle, tstyle) = match m.role.as_str() {
                "user" => ("> ", self.theme.primary_style(), self.theme.fg_style()),
                "tool" => ("⚙ ", self.theme.muted_style(), self.theme.muted_style()),
                _ => ("◆ ", self.theme.info_style(), self.theme.fg_style()),
            };
            for (i, l) in m.text.lines().enumerate() {
                lines.push(Line::from(vec![
                    Span::styled(if i == 0 { prefix } else { "  " }, pstyle),
                    Span::styled(l.to_string(), tstyle),
                ]));
            }
        }
        if lines.is_empty() {
            lines.push(Line::styled(
                "(no messages — type below, /help for commands)",
                self.theme.muted_style(),
            ));
        }
        let total: u16 = lines.len() as u16;
        let height = inner.height;
        // Visible window: bottom-anchored, shifted up by chat_up.
        let bottom = total.saturating_sub(self.chat_up);
        let top = bottom.saturating_sub(height);
        let visible: Vec<Line<'static>> = lines
            .iter()
            .skip(top as usize)
            .take(height as usize)
            .cloned()
            .collect();
        Paragraph::new(Text::from(visible)).render(inner, frame.buffer_mut());
    }

    /// Input box — draft + mode prompt.
    fn render_input(&self, area: Rect, frame: &mut Frame<'_>) {
        let prompt = match self.mode {
            Mode::Normal => "❯ ",
            Mode::NewSession => "new session: ",
            Mode::RenameSession => "rename: ",
        };
        let line = Line::from(vec![
            Span::styled(prompt, self.theme.primary_style()),
            Span::raw(self.input.clone()),
            Span::styled("▌", self.theme.primary_style()),
        ]);
        let block = Panel::new(&self.theme).into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        Paragraph::new(line)
            .wrap(Wrap { trim: false })
            .render(inner, frame.buffer_mut());
    }

    /// Status/footer line.
    fn render_footer(&self, area: Rect, frame: &mut Frame<'_>) {
        let hints = match self.mode {
            Mode::Normal => {
                " enter send · / cmds · ↑ history · tab session · n new · r rename · x cancel · e export · esc quit "
            }
            Mode::NewSession | Mode::RenameSession => " enter ok · esc cancel ",
        };
        let line = Line::from(vec![
            Span::styled(
                if self.message.is_empty() {
                    hints.to_string()
                } else {
                    self.message.clone()
                },
                self.theme.muted_style(),
            ),
        ]);
        Paragraph::new(line).render(area, frame.buffer_mut());
    }

    /// Centered approval popup listing the permission options.
    fn render_approval(&self, frame: &mut Frame<'_>) {
        let Some(p) = self.approvals.first() else {
            return;
        };
        let mut text = format!("{}\n\n", p.title);
        for (i, (_, label)) in p.options.iter().enumerate() {
            text.push_str(&format!("  {}) {}\n", i + 1, label));
        }
        text.push_str("\n  enter/y first · 1-9 pick · esc cancel");
        let w = (text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as u16 + 6)
            .min(frame.area().width.saturating_sub(4));
        let h = (text.lines().count() as u16 + 4).min(frame.area().height.saturating_sub(4));
        let area = Rect {
            x: frame.area().width.saturating_sub(w) / 2,
            y: frame.area().height.saturating_sub(h) / 2,
            width: w,
            height: h,
        };
        let block = Panel::new(&self.theme)
            .title(" approval ")
            .highlight(true, &self.theme)
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        Paragraph::new(text)
            .wrap(Wrap { trim: false })
            .render(inner, frame.buffer_mut());
    }
}
