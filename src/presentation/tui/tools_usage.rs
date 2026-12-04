//! Tools usage mode — tools | commands | markdown (3 cols).

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::{MarkdownBlock, Panel};

use super::app::FilesTuiApp;
use super::theme::selection_bg;
use super::tools::Row;

/// Heuristic one-line description per common command flag.
fn cmd_desc(cmd: &str) -> &'static str {
    if cmd.contains("--version") || cmd.contains("-V") {
        "print version"
    } else if cmd.contains("--help") || cmd.contains("-h") {
        "show help"
    } else if cmd.contains("update") || cmd.contains("upgrade") {
        "self-update"
    } else if cmd.contains("install") {
        "install package"
    } else if cmd.contains("remove") || cmd.contains("uninstall") {
        "remove package"
    } else {
        "run"
    }
}

/// Markdown usage doc for a tool row.
fn usage_md(t: &Row) -> String {
    let mut s = format!("# {}\n\n{}\n\n", t.0, t.1);
    s.push_str(&format!(
        "- **version:** {}\n- **source:** {} ({})\n",
        if t.3.is_empty() { "?" } else { &t.3 },
        t.4,
        t.6
    ));
    if !t.5.is_empty() {
        s.push_str(&format!("- **update:** `{}`\n", t.5));
    }
    s.push_str("\n## Commands\n\n| Command | What it does |\n|---|---|\n");
    for c in &t.2 {
        s.push_str(&format!("| `{c}` | {} |\n", cmd_desc(c)));
    }
    s.push_str("\n## Usage\n\n```bash\n");
    if let Some(first) = t.2.first() {
        s.push_str(first);
        s.push_str(" --help\n");
    }
    s.push_str("```\n");
    s
}

impl FilesTuiApp {
    /// Usage mode: tools | commands | markdown.
    pub(crate) fn render_tools_usage(&mut self, area: Rect, frame: &mut Frame<'_>) {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(20),
                Constraint::Length(24),
                Constraint::Min(0),
            ])
            .split(area);
        self.zones3(cols[0], cols[1], cols[2], false);
        let rows: Vec<Row> = self.tools.list();
        // col 1: tools
        let block = Panel::new(&self.theme).title(" Tools ").into_block();
        let inner = block.inner(cols[0]);
        block.render(cols[0], frame.buffer_mut());
        let lines: Vec<Line<'static>> = rows
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let sel = i == self.tool_sel;
                Line::styled(
                    format!(" {} {}", if sel { "●" } else { " " }, t.0),
                    if sel {
                        Style::new().bg(selection_bg()).add_modifier(Modifier::BOLD)
                    } else {
                        self.theme.fg_style()
                    },
                )
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
        // col 2: commands/options
        let block = Panel::new(&self.theme).title(" Commands ").into_block();
        let inner = block.inner(cols[1]);
        block.render(cols[1], frame.buffer_mut());
        let mut lines = vec![];
        if let Some(t) = rows.get(self.tool_sel) {
            for (i, c) in t.2.iter().enumerate() {
                let sel = i == self.cmd_sel;
                lines.push(Line::from(vec![
                    Span::styled(if sel { "● " } else { "  " }, self.theme.primary_style()),
                    Span::styled(
                        format!("{c:<22}"),
                        if sel {
                            Style::new().bg(selection_bg())
                        } else {
                            self.theme.fg_style()
                        },
                    ),
                    Span::styled(cmd_desc(c), self.theme.muted_style()),
                ]));
            }
            if !t.5.is_empty() {
                lines.push(Line::raw(""));
                lines.push(Line::styled("update", self.theme.muted_style()));
                lines.push(Line::styled(format!("  {}", t.5), self.theme.info_style()));
            }
        }
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
        // col 3: usage markdown
        let block = Panel::new(&self.theme).title(" Usage ").into_block();
        let inner = block.inner(cols[2]);
        block.render(cols[2], frame.buffer_mut());
        if let Some(t) = rows.get(self.tool_sel) {
            if let Some(help) = self.help_cache.get(&t.0) {
                let hl: Vec<Line<'static>> = help
                    .lines()
                    .take(200)
                    .map(|l| Line::from(l.to_string()))
                    .collect();
                Paragraph::new(ratatui::text::Text::from(hl)).render(inner, frame.buffer_mut());
                return;
            }
            let md = usage_md(t);
            let text = MarkdownBlock::new(&self.theme).content(&md).into_text();
            Paragraph::new(text).render(inner, frame.buffer_mut());
        }
    }
}
