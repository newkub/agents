//! Tools tab — table rendering, PM sidebar, detail pane.
//! Split from `tools.rs`.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::app::FilesTuiApp;
use super::theme::selection_bg;
use super::tools::Row;

/// Package-manager display order for the sidebar.
const PMS: &[&str] = &[
    "cargo", "npm", "bun", "scoop", "winget", "mise", "brew", "pipx", "custom",
];

impl FilesTuiApp {
    /// Draw Tools — PM sidebar | table/detail or usage 3-col.
    pub(crate) fn render_tools(&mut self, area: Rect, frame: &mut Frame<'_>) {
        if self.tools_usage {
            self.render_tools_usage(area, frame);
        } else {
            self.render_tools_table(area, frame);
        }
    }

    /// Table mode: PM sidebar | rows | detail.
    fn render_tools_table(&mut self, area: Rect, frame: &mut Frame<'_>) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(12),
                Constraint::Min(0),
                Constraint::Length(36),
            ])
            .split(area);
        self.register_zones(cols.as_ref());
        self.render_pm_sidebar(cols[0], frame);
        let rows: Vec<Row> = self.tools.list();
        let status = if self.tool_status.is_empty() {
            self.tools.status().to_string()
        } else {
            self.tool_status.clone()
        };
        let block = Panel::new(&self.theme)
            .title(format!(" Tools — {status} · U:usage p:pin v:u x:R "))
            .into_block();
        let inner = block.inner(cols[1]);
        block.render(cols[1], frame.buffer_mut());
        let lines: Vec<Line<'static>> = rows
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let sel = i == self.tool_sel;
                let style = if sel {
                    Style::new().bg(selection_bg()).add_modifier(Modifier::BOLD)
                } else {
                    self.theme.fg_style()
                };
                Line::from(vec![
                    Span::styled(
                        format!(
                            "{:<21}",
                            format!(
                                "{}{}",
                                if self.tool_pinned(&t.0) {
                                    "📌 "
                                } else {
                                    "  "
                                },
                                t.0
                            )
                        ),
                        if sel {
                            style
                        } else {
                            self.theme.primary_style()
                        },
                    ),
                    Span::styled(
                        format!(
                            "{:<10} ",
                            if t.3.is_empty() {
                                "-".into()
                            } else {
                                t.3.clone()
                            }
                        ),
                        self.theme.muted_style(),
                    ),
                    Span::styled(
                        if t.5.is_empty() { "" } else { "↑ " },
                        self.theme.warning_style(),
                    ),
                    Span::styled(format!("  {}", t.6), self.theme.muted_style()),
                ])
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
        self.render_tool_detail(cols[2], frame, rows.get(self.tool_sel));
    }

    /// Mouse zones for the 3-column tools layout.
    fn register_zones(&mut self, cols: &[Rect]) {
        use super::state::{MouseZone, ZoneKind};
        self.mouse_zones.push(MouseZone {
            area: cols[0],
            kind: ZoneKind::Panel(0),
        });
        let inner = Panel::new(&self.theme)
            .title("")
            .into_block()
            .inner(cols[1]);
        self.mouse_zones.push(MouseZone {
            area: cols[1],
            kind: ZoneKind::Item {
                panel: 1,
                content: inner,
            },
        });
        self.mouse_zones.push(MouseZone {
            area: cols[2],
            kind: ZoneKind::Scroll(2),
        });
    }

    /// PM-grouped sidebar (shared by both modes).
    fn render_pm_sidebar(&self, area: Rect, frame: &mut Frame<'_>) {
        let rows: Vec<Row> = self.tools.list();
        let block = Panel::new(&self.theme).title(" Source ").into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let mut lines: Vec<Line<'static>> = vec![];
        for pm in PMS {
            let n = rows.iter().filter(|t| t.4 == *pm).count();
            if n > 0 {
                lines.push(Line::from(vec![
                    Span::styled(format!("{pm:<10}"), self.theme.primary_style()),
                    Span::styled(format!("({n})"), self.theme.muted_style()),
                ]));
            }
        }
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }

    /// Detail pane for the selected tool.
    fn render_tool_detail(&self, area: Rect, frame: &mut Frame<'_>, t: Option<&Row>) {
        let block = Panel::new(&self.theme).title(" Detail ").into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let mut lines = vec![];
        if let Some(t) = t {
            lines.push(Line::styled("name", self.theme.muted_style()));
            lines.push(Line::styled(format!("  {}", t.0), self.theme.fg_style()));
            lines.push(Line::raw(""));
            lines.push(Line::styled("desc", self.theme.muted_style()));
            lines.push(Line::styled(format!("  {}", t.1), self.theme.fg_style()));
            lines.push(Line::raw(""));
            lines.push(Line::styled("version", self.theme.muted_style()));
            lines.push(Line::styled(
                if t.3.is_empty() {
                    "  (press v)".into()
                } else {
                    format!("  {}", t.3)
                },
                self.theme.fg_style(),
            ));
            lines.push(Line::raw(""));
            lines.push(Line::styled("source", self.theme.muted_style()));
            lines.push(Line::styled(
                format!("  {} · {}", t.4, t.6),
                self.theme.fg_style(),
            ));
            lines.push(Line::raw(""));
            lines.push(Line::styled("commands", self.theme.muted_style()));
            for c in &t.2 {
                lines.push(Line::styled(format!("  {c}"), self.theme.info_style()));
            }
            if !t.5.is_empty() {
                lines.push(Line::raw(""));
                lines.push(Line::styled("update", self.theme.muted_style()));
                lines.push(Line::styled(format!("  {}", t.5), self.theme.fg_style()));
            }
        } else {
            lines.push(Line::styled(
                "(no tools — scan runs in background)",
                self.theme.muted_style(),
            ));
        }
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }
}
