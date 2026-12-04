//! Center preview pane — markdown/code/plain rendering.

use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::{MarkdownBlock, Panel};

use crate::application::ports::Preview;

use super::app::{FilesTuiApp, Focus};
use super::widgets;

impl FilesTuiApp {
    pub(crate) fn render_preview(&self, area: Rect, frame: &mut Frame<'_>) {
        let focused = self.focus == Focus::Preview;
        let sel = self.uc.selected_entry();
        let name = sel
            .map(|e| e.name.clone())
            .unwrap_or_else(|| "preview".into());
        let icon = sel
            .map(|e| {
                if e.kind == crate::domain::models::FileKind::Dir {
                    super::icons::dir_icon()
                } else {
                    super::icons::icon_for(
                        &e.name,
                        false,
                        e.kind == crate::domain::models::FileKind::Symlink,
                    )
                }
            })
            .unwrap_or("");
        let mode = if self.preview_hex {
            " ⬚ hex "
        } else if self.preview_edit {
            " ✎ edit "
        } else if self.preview_diff {
            " ± diff "
        } else {
            ""
        };
        let block = Panel::new(&self.theme)
            .title(format!(
                " {icon} {name}{mode}{}",
                if focused { " ●" } else { "" }
            ))
            .highlight(focused, &self.theme)
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());

        if self.preview_hex {
            self.render_hex(inner, frame);
            return;
        }
        if self.preview_edit {
            let lines: Vec<ratatui::text::Line<'static>> = self
                .edit_buf
                .lines()
                .map(|l| ratatui::text::Line::from(l.to_string()))
                .collect();
            ratatui::widgets::Paragraph::new(ratatui::text::Text::from(lines))
                .scroll((0, 0))
                .render(inner, frame.buffer_mut());
            self.render_completion(inner, frame);
            return;
        }

        if self.preview_diff {
            let content = self.preview_diff_text.clone().unwrap_or_default();
            let lines: Vec<ratatui::text::Line<'static>> = content
                .lines()
                .take(2000)
                .map(|l| {
                    let (style, text) = if l.starts_with("+++") || l.starts_with("---") {
                        (self.theme.primary_style(), l.to_string())
                    } else if l.starts_with("@@") {
                        (
                            self.theme.info_style().add_modifier(Modifier::BOLD),
                            l.to_string(),
                        )
                    } else if l.starts_with('+') {
                        (Style::new().fg(Color::Rgb(0x57, 0xab, 0x5a)), l.to_string())
                    } else if l.starts_with('-') {
                        (Style::new().fg(Color::Rgb(0xe5, 0x53, 0x4b)), l.to_string())
                    } else {
                        (self.theme.fg_style(), l.to_string())
                    };
                    ratatui::text::Line::styled(text, style)
                })
                .collect();
            Paragraph::new(Text::from(lines))
                .scroll((self.preview_scroll, 0))
                .render(inner, frame.buffer_mut());
            return;
        }

        if let Some(text) = &self.code_text {
            Paragraph::new(text.clone())
                .scroll((self.preview_scroll, 0))
                .render(inner, frame.buffer_mut());
            return;
        }
        let is_md = matches!(
            &self.preview,
            Some(Preview::Text {
                is_markdown: true,
                ..
            })
        );
        if is_md {
            if let Some(Preview::Text { lines, .. }) = &self.preview {
                let content = lines.join("\n");
                let text = MarkdownBlock::new(&self.theme)
                    .content(&content)
                    .into_text();
                Paragraph::new(text)
                    .scroll((self.preview_scroll, 0))
                    .render(inner, frame.buffer_mut());
                return;
            }
        }
        let mut lines = widgets::preview_lines(
            self.preview_target().as_ref(),
            self.preview.as_ref(),
            &self.theme,
        );
        if self.settings.get("preview.line_numbers", "off") == "on" {
            for (i, l) in lines.iter_mut().enumerate() {
                l.spans.insert(
                    0,
                    ratatui::text::Span::styled(format!("{:>4} ", i + 1), self.theme.muted_style()),
                );
            }
        }
        let mut para = Paragraph::new(Text::from(lines)).scroll((self.preview_scroll, 0));
        if self.settings.get("preview.wrap", "off") == "on" {
            para = para.wrap(ratatui::widgets::Wrap { trim: false });
        }
        para.render(inner, frame.buffer_mut());
    }
}

impl FilesTuiApp {
    /// Entry the preview pane should show — tree/accordion selection wins
    /// over the flat list selection so folders get their icon + listing.
    pub(crate) fn preview_target(&self) -> Option<crate::domain::models::FileEntry> {
        // Places panel (pin/recent) selection — always a directory.
        if self.focus == super::app::Focus::Tree && !self.accordion {
            let p = if self.tree_tab == 0 {
                self.pinned_dirs.get(self.tree_sel)
            } else {
                self.recent_dirs.get(self.tree_sel)
            }?;
            let md = std::fs::symlink_metadata(p).ok();
            let is_dir = md.as_ref().map(|m| m.is_dir()).unwrap_or(true);
            return Some(crate::domain::models::FileEntry {
                name: p
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| p.display().to_string()),
                path: p.clone(),
                kind: if is_dir {
                    crate::domain::models::FileKind::Dir
                } else {
                    crate::domain::models::FileKind::File
                },
                size: md.as_ref().map(|m| m.len()).unwrap_or(0),
                modified: md.and_then(|m| m.modified().ok()),
                is_hidden: p
                    .file_name()
                    .map(|n| n.to_string_lossy().starts_with('.'))
                    .unwrap_or(false),
            });
        }
        if self.focus == super::app::Focus::Tree || self.accordion {
            let row = self.tree_rows.get(self.tree_sel)?;
            let md = std::fs::symlink_metadata(&row.path).ok();
            let is_dir = md.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let is_link = md
                .as_ref()
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            return Some(crate::domain::models::FileEntry {
                name: row.name.clone(),
                path: row.path.clone(),
                kind: if is_dir {
                    crate::domain::models::FileKind::Dir
                } else if is_link {
                    crate::domain::models::FileKind::Symlink
                } else {
                    crate::domain::models::FileKind::File
                },
                size: md.as_ref().map(|m| m.len()).unwrap_or(0),
                modified: md.and_then(|m| m.modified().ok()),
                is_hidden: row.name.starts_with('.'),
            });
        }
        self.uc.selected_entry().cloned()
    }
}

impl FilesTuiApp {
    /// Hex+ASCII dump of the selected file (first 4 KiB).
    fn render_hex(&self, area: Rect, frame: &mut Frame<'_>) {
        let Some(entry) = self.preview_target() else {
            return;
        };
        let bytes = std::fs::read(&entry.path).unwrap_or_default();
        let mut lines: Vec<Line<'static>> = vec![];
        for (i, chunk) in bytes.chunks(16).take(256).enumerate() {
            let off = format!("{:08x}  ", i * 16);
            let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
            let asc: String = chunk
                .iter()
                .map(|&b| {
                    if (0x20..0x7f).contains(&b) {
                        b as char
                    } else {
                        '.'
                    }
                })
                .collect();
            lines.push(Line::from(vec![
                Span::styled(off, self.theme.muted_style()),
                Span::styled(format!("{:<48} ", hex.join(" ")), self.theme.fg_style()),
                Span::styled(asc, self.theme.info_style()),
            ]));
        }
        Paragraph::new(Text::from(lines))
            .scroll((self.preview_scroll, 0))
            .render(area, frame.buffer_mut());
    }
}
