//! Notes tab — rendering, note templates, export-all. Split from `notes.rs`.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::{MarkdownBlock, Panel};

use super::app::FilesTuiApp;
use super::theme::selection_bg;

impl FilesTuiApp {
    /// Draw the Notes tab — sidebar | markdown.
    pub(crate) fn render_notes(&mut self, area: Rect, frame: &mut Frame<'_>) {
        let h = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(26), Constraint::Min(0)])
            .split(area);
        self.zones2(h[0], h[1]);
        let notes = self.note_rows();
        let title = if self.note_filter.is_empty() {
            " Notes ".to_string()
        } else {
            format!(" Notes /{} ", self.note_filter)
        };
        let block = Panel::new(&self.theme).title(title).into_block();
        let inner = block.inner(h[0]);
        block.render(h[0], frame.buffer_mut());
        let lines: Vec<Line<'static>> = notes
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let sel = i == self.note_sel;
                let style = if sel {
                    Style::new().bg(selection_bg()).add_modifier(Modifier::BOLD)
                } else {
                    self.theme.fg_style()
                };
                Line::from(vec![
                    Span::styled(if sel { "● " } else { "  " }, self.theme.primary_style()),
                    Span::styled(format!("{} ", n.0), style),
                    Span::styled(
                        crate::domain::operations::format_size(n.2),
                        self.theme.muted_style(),
                    ),
                ])
            })
            .collect();
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());

        let block = Panel::new(&self.theme)
            .title(format!(
                " {} · n:new · e:edit · d:del ",
                notes
                    .get(self.note_sel)
                    .map(|n| n.0.as_str())
                    .unwrap_or("—")
            ))
            .into_block();
        let inner = block.inner(h[1]);
        block.render(h[1], frame.buffer_mut());
        if let Some(n) = notes.get(self.note_sel) {
            let content = self.notes.read(&n.1);
            let text = MarkdownBlock::new(&self.theme)
                .content(&content)
                .into_text();
            Paragraph::new(text)
                .scroll((self.note_scroll, 0))
                .render(inner, frame.buffer_mut());
        } else {
            Paragraph::new("(no notes — n to create)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
        }
    }

    /// `.tui.toml [templates] name = "content"` — seed a new note.
    pub(crate) fn apply_note_template(&self, name: &str, path: &std::path::Path) {
        for d in self.uc.cwd().ancestors() {
            let cfg = d.join(".tui.toml");
            let Ok(text) = std::fs::read_to_string(&cfg) else {
                continue;
            };
            let mut in_t = false;
            for line in text.lines() {
                let t = line.trim();
                if t.starts_with('[') {
                    in_t = t == "[templates]";
                    continue;
                }
                if in_t {
                    if let Some((k, v)) = t.split_once('=') {
                        if k.trim() == name {
                            let content = v.trim().trim_matches('"');
                            let _ = std::fs::write(path, content);
                            return;
                        }
                    }
                }
            }
        }
    }

    /// `E` — export ALL notes into one `.md` at `.tui/notes-export.md`.
    pub(crate) fn notes_export_all(&mut self) {
        let dir = crate::application::paths::tui_dir(self.uc.cwd());
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("notes-export.md");
        let mut out = String::from(
            "# Notes export

",
        );
        for (name, p, _) in self.note_rows() {
            let body = std::fs::read_to_string(&p).unwrap_or_default();
            out.push_str(&format!(
                "## {name}

{body}

---

"
            ));
        }
        match std::fs::write(&path, out) {
            Ok(()) => {
                self.toast("Exported", ratatui_ui::toast::ToastLevel::Success);
            }
            Err(e) => self.toast(e.to_string(), ratatui_ui::toast::ToastLevel::Error),
        }
    }
}
