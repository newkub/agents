//! Command palette — `:` opens a fuzzy command list; Enter runs it.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::palette_cmds::{filter_commands, PALETTE_TABS};

use super::app::{FilesTuiApp, Mode};
use super::theme::selection_bg;

#[derive(Debug, Clone, Copy)]
pub enum PaletteAction {
    Tab(usize),
    ToggleGit,
    Yank,
    Paste,
    Rename,
    NewFile,
    NewDir,
    Delete,
    Open,
    CopyPath,
    Filter,
    GitStage,
    GitCommit,
    GitPush,
    GitRefresh,
    AgentNew,
    AgentChat,
    TaskNew,
    TaskKanban,
    ToolRescan,
    Ask,
    Accordion,
    PreviewEdit,
    PreviewDiff,
    GitFetch,
    GitPull,
    Help,
    Quit,
    ContentSearch,
}

impl FilesTuiApp {
    /// Palette key handling — `Mode::Palette`.
    pub(crate) fn palette_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let count = filter_commands(&self.input, self.palette_tab).len();
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.input.clear();
                self.palette_sel = 0;
            }
            KeyCode::Enter => {
                let rows = filter_commands(&self.input, self.palette_tab);
                if let Some((_, _, action, _)) = rows.get(self.palette_sel).copied() {
                    self.input.clear();
                    self.palette_sel = 0;
                    self.mode = Mode::Normal;
                    self.run_palette_action(action);
                }
            }
            KeyCode::Up => self.palette_sel = self.palette_sel.saturating_sub(1),
            KeyCode::Down => {
                self.palette_sel = (self.palette_sel + 1).min(count.saturating_sub(1));
            }
            KeyCode::Left => {
                self.palette_tab = (self.palette_tab + PALETTE_TABS.len() - 1) % PALETTE_TABS.len();
                self.palette_sel = 0;
            }
            KeyCode::Right | KeyCode::Tab => {
                self.palette_tab = (self.palette_tab + 1) % PALETTE_TABS.len();
                self.palette_sel = 0;
            }
            KeyCode::Backspace => {
                self.input.pop();
                self.palette_sel = 0;
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.input.push(c);
                self.palette_sel = 0;
            }
            _ => {}
        }
    }

    pub(crate) fn render_palette(&self, area: Rect, frame: &mut Frame<'_>) {
        let rows = filter_commands(&self.input, self.palette_tab);
        let height = (rows.len() as u16 + 5).min(18).min(area.height);
        let w = (area.width * 3 / 5).clamp(40, 84);
        let x = area.x + (area.width.saturating_sub(w)) / 2;
        let y = area.y + (area.height.saturating_sub(height)) / 3;
        let rect = Rect::new(x, y, w, height);
        Clear.render(rect, frame.buffer_mut());
        let block = Panel::new(&self.theme)
            .title(" Commands — Ctrl+K/:: close · Enter run ")
            .into_block();
        let inner = block.inner(rect);
        block.render(rect, frame.buffer_mut());
        let tabs_line = Line::from(
            PALETTE_TABS
                .iter()
                .enumerate()
                .flat_map(|(i, t)| {
                    let style = if i == self.palette_tab {
                        self.theme
                            .primary_style()
                            .add_modifier(ratatui::style::Modifier::BOLD)
                    } else {
                        self.theme.muted_style()
                    };
                    vec![
                        ratatui::text::Span::styled(format!(" {t} "), style),
                        ratatui::text::Span::styled("·", self.theme.muted_style()),
                    ]
                })
                .collect::<Vec<_>>(),
        );
        let mut lines: Vec<Line<'static>> = vec![tabs_line];
        lines.extend(
            rows.iter()
                .take(inner.height as usize)
                .enumerate()
                .map(|(i, (label, hint, _, _))| {
                    let sel = i == self.palette_sel.min(rows.len().saturating_sub(1));
                    let style = if sel {
                        Style::new().bg(selection_bg())
                    } else {
                        self.theme.fg_style()
                    };
                    Line::from(vec![
                        Span::styled(format!("{label:<28}"), style),
                        Span::styled(*hint, self.theme.muted_style()),
                    ])
                })
                .collect::<Vec<_>>(),
        );
        lines.insert(
            0,
            Line::from(vec![
                Span::styled(": ", self.theme.primary_style()),
                Span::raw(self.input.clone()),
                Span::styled("█", self.theme.primary_style()),
            ]),
        );
        let v = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Min(0),
            ])
            .split(inner);
        Paragraph::new(lines.remove(0)).render(v[0], frame.buffer_mut());
        Paragraph::new(lines.remove(0)).render(v[1], frame.buffer_mut());
        Paragraph::new(ratatui::text::Text::from(lines)).render(v[2], frame.buffer_mut());
    }
}
