//! Tree/Places pane rendering — split from `panes.rs` (250-line rule).

use ratatui::layout::Rect;
use ratatui::text::{Line, Text};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::app::{FilesTuiApp, Focus};
use super::widgets;

impl FilesTuiApp {
    pub(crate) fn render_tree(&mut self, area: Rect, frame: &mut Frame<'_>) {
        let focused = self.focus == Focus::Tree;
        let title = if self.accordion {
            let cwd = self.uc.cwd();
            let crumb = cwd
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| cwd.display().to_string());
            format!(" Files ≡ {crumb} {} ", if focused { "●" } else { "" })
        } else {
            let tabs = ["📌 pin", "🕘 recent"];
            format!(
                " Places {} {} ",
                tabs[self.tree_tab.min(1)],
                if focused { "●" } else { "" }
            )
        };
        let block = Panel::new(&self.theme)
            .title(title)
            .highlight(focused, &self.theme)
            .into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());

        let page = inner.height as usize;
        if page > 0 {
            if self.tree_sel < self.tree_scroll {
                self.tree_scroll = self.tree_sel;
            } else if self.tree_sel >= self.tree_scroll + page {
                self.tree_scroll = self.tree_sel + 1 - page;
            }
        }

        let lines: Vec<Line<'static>> = if self.accordion {
            self.tree_dir_lines()
        } else if self.tree_tab == 0 {
            self.pinned_dirs
                .iter()
                .enumerate()
                .map(|(i, p)| dir_line(p, i == self.tree_sel, &self.theme))
                .collect()
        } else {
            self.recent_dirs
                .iter()
                .enumerate()
                .map(|(i, p)| dir_line(p, i == self.tree_sel, &self.theme))
                .collect()
        };
        let lines: Vec<Line<'static>> = lines
            .into_iter()
            .map(|l| fit_width(l, inner.width))
            .collect();
        let para = Paragraph::new(Text::from(lines)).scroll((self.tree_scroll as u16, 0));
        para.render(inner, frame.buffer_mut());
    }

    /// Tree rows as lines (accordion mode / shared).
    pub(crate) fn tree_dir_lines(&self) -> Vec<Line<'static>> {
        let cwd = self.uc.cwd().to_path_buf();
        let max_depth = if self.pin_mode == 2 { 2 } else { usize::MAX };
        self.tree_rows
            .iter()
            .filter(|r| r.depth <= max_depth)
            .enumerate()
            .map(|(i, row)| {
                widgets::tree_row(
                    &row.name,
                    row.depth,
                    row.expanded,
                    row.path == cwd,
                    i == self.tree_sel,
                    self.file_git.get(&row.path),
                    &self.theme,
                )
            })
            .collect()
    }
}

/// One dir row for pin/recent lists.
fn dir_line(p: &std::path::Path, sel: bool, theme: &ratatui_ui::Theme) -> Line<'static> {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| p.display().to_string());
    widgets::tree_row(&name, 0, true, false, sel, None, theme)
}

/// Truncate a line to `width` cells with `…` — prevents panel overflow.
fn fit_width(line: Line<'static>, width: u16) -> Line<'static> {
    use unicode_width::UnicodeWidthStr;
    let w = width as usize;
    let mut used = 0usize;
    let mut spans = Vec::new();
    for span in line.spans {
        let sw = UnicodeWidthStr::width(span.content.as_ref());
        if used + sw <= w {
            used += sw;
            spans.push(span);
        } else {
            let room = w.saturating_sub(used);
            if room > 1 {
                let mut text = String::new();
                let mut tw = 0usize;
                for c in span.content.chars() {
                    let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
                    if tw + cw + 1 > room {
                        break;
                    }
                    tw += cw;
                    text.push(c);
                }
                spans.push(ratatui::text::Span::styled(format!("{text}…"), span.style));
            }
            break;
        }
    }
    Line::from(spans)
}
