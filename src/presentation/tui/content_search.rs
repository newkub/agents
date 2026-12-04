//! Content search — `\` opens a query input; Enter runs `rg` under the
//! cwd and lists `path:line` hits; Enter on a hit opens the file.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::{toast::ToastLevel, Panel};

use super::app::{FilesTuiApp, Mode};
use super::theme::selection_bg;

impl FilesTuiApp {
    /// `\` in Files view — open content search.
    pub(crate) fn open_content_search(&mut self) {
        self.mode = Mode::ContentSearch;
        self.input.clear();
        self.content_hits.clear();
        self.content_sel = 0;
        self.content_done = false;
    }

    /// Keys while `Mode::ContentSearch`.
    pub(crate) fn content_search_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.input.clear();
                self.content_hits.clear();
                self.content_done = false;
            }
            KeyCode::Enter => {
                if !self.content_done {
                    self.run_content_search();
                } else {
                    self.open_content_hit();
                }
            }
            KeyCode::Up if self.content_done => {
                self.content_sel = self.content_sel.saturating_sub(1);
            }
            KeyCode::Down if self.content_done => {
                self.content_sel =
                    (self.content_sel + 1).min(self.content_hits.len().saturating_sub(1));
            }
            KeyCode::Backspace if !self.content_done => {
                self.input.pop();
            }
            KeyCode::Char(c)
                if !self.content_done
                    && !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                self.input.push(c);
            }
            _ => {}
        }
    }

    /// Run the query through the system search adapter.
    fn run_content_search(&mut self) {
        let q = self.input.trim().to_string();
        if q.is_empty() {
            return;
        }
        match self.uc.search_content(&q, 200) {
            Ok(hits) => {
                self.content_hits = hits;
                self.content_sel = 0;
                self.content_done = true;
                if self.content_hits.is_empty() {
                    self.toast("No matches", ToastLevel::Info);
                }
            }
            Err(e) => self.toast(e.to_string(), ToastLevel::Error),
        }
    }

    /// Jump to the selected hit's file and line.
    fn open_content_hit(&mut self) {
        let Some(hit) = self.content_hits.get(self.content_sel).cloned() else {
            return;
        };
        let parent = hit.path.parent().map(std::path::Path::to_path_buf);
        let name = hit
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        if let Some(dir) = parent {
            if self.uc.navigate_to(&dir).is_ok() {
                self.after_nav();
                if let Some(name) = name {
                    if let Some(pos) = self.uc.entries().iter().position(|e| e.name == name) {
                        self.uc.select_index(pos);
                        self.ensure_selected_visible();
                    }
                }
            }
        }
        self.mode = Mode::Normal;
        self.input.clear();
        self.content_hits.clear();
        self.content_done = false;
        // preview shows the file; the hit line is noted in the toast
        self.toast(
            format!("{}:{}", hit.path.display(), hit.line),
            ToastLevel::Info,
        );
    }

    /// Search overlay — query input, then the hit list.
    pub(crate) fn render_content_search(&self, area: Rect, frame: &mut Frame<'_>) {
        let w = (area.width * 3 / 5).clamp(50, 100);
        let rows = if self.content_done {
            (self.content_hits.len() as u16 + 4).min(20)
        } else {
            6
        };
        let h = rows.min(area.height);
        let x = area.x + (area.width.saturating_sub(w)) / 2;
        let y = area.y + (area.height.saturating_sub(h)) / 3;
        let rect = Rect::new(x, y, w, h);
        Clear.render(rect, frame.buffer_mut());
        let block = Panel::new(&self.theme)
            .title(" Search content — rg — Enter run/open · Esc close ")
            .into_block();
        let inner = block.inner(rect);
        block.render(rect, frame.buffer_mut());

        let v = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(0)])
            .split(inner);
        let input_line = Line::from(vec![
            Span::styled("> ", self.theme.primary_style()),
            Span::raw(self.input.clone()),
            Span::styled("█", self.theme.primary_style()),
        ]);
        Paragraph::new(input_line).render(v[0], frame.buffer_mut());

        if self.content_done {
            let lines: Vec<Line<'static>> = self
                .content_hits
                .iter()
                .take(v[1].height as usize)
                .enumerate()
                .map(|(i, hit)| {
                    let sel = i == self.content_sel;
                    let style = if sel {
                        Style::new().bg(selection_bg())
                    } else {
                        self.theme.fg_style()
                    };
                    let rel = hit
                        .path
                        .strip_prefix(self.uc.cwd())
                        .unwrap_or(&hit.path)
                        .display()
                        .to_string();
                    Line::from(vec![
                        Span::styled(format!("{:<38} {:>4} ", rel, hit.line), style),
                        Span::styled(hit.text.clone(), self.theme.muted_style()),
                    ])
                })
                .collect();
            Paragraph::new(ratatui::text::Text::from(lines)).render(v[1], frame.buffer_mut());
        } else {
            Paragraph::new(Line::from(Span::styled(
                " type a query, Enter to search ",
                self.theme.muted_style(),
            )))
            .render(v[1], frame.buffer_mut());
        }
    }
}
