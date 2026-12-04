//! LSP completion popup for preview edit mode — debounced
//! `textDocument/completion` requests, ↑/↓ select, Tab/→ accept,
//! Esc dismiss. State lives in [`CompletionState`]; logic in
//! `impl FilesTuiApp` blocks here to keep `keys.rs`/`app.rs` lean.

use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;

use super::app::{FilesTuiApp, Mode};
use super::theme::selection_bg;

/// Idle time after the last edit before a completion request fires.
const DEBOUNCE: Duration = Duration::from_millis(300);
/// Give up waiting for a server response after this long.
const REQ_TIMEOUT: Duration = Duration::from_secs(3);
/// Max popup rows.
const MAX_SHOWN: usize = 12;

/// Completion popup state (one field on the app).
pub(crate) struct CompletionState {
    /// Raw labels from the last server response.
    pub items: Vec<String>,
    /// Selected index into the *filtered* list.
    pub sel: usize,
    /// In-flight request id (see `LspManager::poll_completion`).
    pub req: Option<u64>,
    /// When `req` was sent (timeout guard).
    pub req_at: Instant,
    /// Buffer changed since last request.
    pub dirty: bool,
    /// When the buffer last changed (debounce).
    pub dirty_at: Instant,
}

impl Default for CompletionState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            sel: 0,
            req: None,
            req_at: Instant::now(),
            dirty: false,
            dirty_at: Instant::now(),
        }
    }
}

impl FilesTuiApp {
    /// Called from `edit_key` after every buffer/cursor mutation.
    pub(crate) fn mark_edit(&mut self) {
        self.completion.dirty = true;
        self.completion.dirty_at = Instant::now();
    }

    /// Called every tick — polls pending responses, fires debounced
    /// requests. No-ops outside preview edit mode.
    pub(crate) fn tick_completion(&mut self) {
        if self.mode != Mode::PreviewEdit || !self.preview_edit {
            if self.completion.dirty || self.completion.req.is_some() {
                self.completion = CompletionState::default();
            }
            return;
        }
        if let Some(id) = self.completion.req {
            if let Some(labels) = self.lsp.poll_completion(id) {
                self.completion.req = None;
                self.completion.items = labels;
                self.completion.sel = 0;
            } else if self.completion.req_at.elapsed() > REQ_TIMEOUT {
                self.completion.req = None;
            }
        }
        if self.completion.dirty
            && self.completion.req.is_none()
            && self.completion.dirty_at.elapsed() >= DEBOUNCE
        {
            self.completion.dirty = false;
            self.request_completion_now();
        }
    }

    /// Word-char prefix immediately before the cursor: `(byte_start, prefix)`.
    fn prefix_range(&self) -> Option<(usize, String)> {
        let before = self.edit_buf.get(..self.edit_cur)?;
        let start = before
            .char_indices()
            .rev()
            .find(|(_, c)| !(c.is_alphanumeric() || *c == '_'))
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(0);
        let prefix = before.get(start..)?.to_string();
        (!prefix.is_empty()).then_some((start, prefix))
    }

    /// 0-based (line, col-in-chars) of the cursor for LSP.
    fn cursor_pos(&self) -> (u32, u32) {
        let before = &self.edit_buf[..self.edit_cur.min(self.edit_buf.len())];
        let line = before.bytes().filter(|b| *b == b'\n').count() as u32;
        let col = before.rsplit('\n').next().unwrap_or("").chars().count() as u32;
        (line, col)
    }

    /// Items matching the current word prefix (what the popup shows).
    fn shown_items(&self) -> Vec<String> {
        let Some((_, prefix)) = self.prefix_range() else {
            return Vec::new();
        };
        let lower = prefix.to_lowercase();
        self.completion
            .items
            .iter()
            .filter(|s| s.to_lowercase().starts_with(&lower))
            .take(MAX_SHOWN)
            .cloned()
            .collect()
    }

    fn request_completion_now(&mut self) {
        let Some(entry) = self.uc.selected_entry() else {
            self.completion.items.clear();
            return;
        };
        if self.prefix_range().is_none() {
            self.completion.items.clear();
            return;
        }
        let path = entry.path.clone();
        let (line, col) = self.cursor_pos();
        match self
            .lsp
            .request_completion(&path, line, col, &self.edit_buf)
        {
            Some(id) => {
                self.completion.req = Some(id);
                self.completion.req_at = Instant::now();
                self.completion.sel = 0;
            }
            None => self.completion.items.clear(),
        }
    }

    /// Edit-mode key hook — returns `true` when the key was consumed by
    /// the popup (Up/Down/Tab/→/Esc with visible items).
    pub(crate) fn edit_completion_key(&mut self, key: KeyEvent) -> bool {
        if self.shown_items().is_empty() {
            return false;
        }
        let n = self.shown_items().len();
        match key.code {
            KeyCode::Up => {
                self.completion.sel = (self.completion.sel + n - 1) % n;
            }
            KeyCode::Down => {
                self.completion.sel = (self.completion.sel + 1) % n;
            }
            KeyCode::Tab | KeyCode::Right => self.accept_completion(),
            KeyCode::Esc => self.completion = CompletionState::default(),
            _ => return false,
        }
        true
    }

    /// Replace the current word prefix with the selected label.
    fn accept_completion(&mut self) {
        let items = self.shown_items();
        let Some((start, _)) = self.prefix_range() else {
            return;
        };
        let Some(item) = items.get(self.completion.sel.min(items.len().saturating_sub(1))) else {
            return;
        };
        let item = item.clone();
        self.edit_buf.replace_range(start..self.edit_cur, &item);
        self.edit_cur = start + item.len();
        self.completion.items.clear();
        self.completion.sel = 0;
        self.mark_edit(); // retrigger for chained completions
    }

    /// Render the popup at the bottom of the preview pane (edit mode).
    pub(crate) fn render_completion(&self, inner: Rect, frame: &mut Frame<'_>) {
        let items = self.shown_items();
        if items.is_empty() || inner.height < 3 {
            return;
        }
        let sel = self.completion.sel.min(items.len() - 1);
        let h = (items.len() as u16 + 1)
            .min(MAX_SHOWN as u16 + 1)
            .min(inner.height);
        let area = Rect::new(
            inner.x + 1,
            inner.bottom().saturating_sub(h),
            inner.width.saturating_sub(2),
            h,
        );
        let lines: Vec<Line<'static>> = items
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let style = if i == sel {
                    Style::new()
                        .fg(self.theme.fg)
                        .bg(selection_bg())
                        .add_modifier(ratatui::style::Modifier::BOLD)
                } else {
                    self.theme.fg_style()
                };
                Line::styled(s.clone(), style)
            })
            .collect();
        Paragraph::new(lines)
            .style(Style::new().bg(self.theme.bg))
            .render(area, frame.buffer_mut());
    }
}
