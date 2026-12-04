//! Ask overlay (`a`) — ask ZeroClaw agent or open a Google search.
//! `Tab` toggles mode; `Enter` submits; response streams into `ask_input`.

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::{Clear, Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::app::{FilesTuiApp, Mode};

impl FilesTuiApp {
    /// Ask-mode keys.
    pub(crate) fn ask_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.ask_input.clear();
            }
            KeyCode::Tab => self.ask_mode = 1 - self.ask_mode,
            KeyCode::Enter => self.ask_submit(),
            KeyCode::Backspace => {
                self.ask_input.pop();
            }
            KeyCode::Char(c) => self.ask_input.push(c),
            _ => {}
        }
    }

    /// Submit: google mode opens browser; agent mode spawns zeroclaw.
    fn ask_submit(&mut self) {
        let q = self.ask_input.trim().to_string();
        if q.is_empty() || self.ask_busy {
            return;
        }
        if self.ask_mode == 1 {
            let url = format!("https://www.google.com/search?q={}", q.replace(' ', "+"));
            let _ = open::that(&url);
            self.mode = Mode::Normal;
            return;
        }
        self.ask_busy = true;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let out = std::process::Command::new("zeroclaw")
                .args(["agent", "-m", &q])
                .output()
                .map(|o| {
                    let s = String::from_utf8_lossy(&o.stdout).to_string();
                    let e = String::from_utf8_lossy(&o.stderr).to_string();
                    if s.trim().is_empty() {
                        e
                    } else {
                        s
                    }
                })
                .unwrap_or_else(|e| format!("zeroclaw failed: {e}"));
            let _ = tx.send(out);
        });
        self.ask_rx = Some(rx);
        self.ask_input.push('\n');
    }

    /// Draw the ask overlay.
    pub(crate) fn render_ask(&self, area: Rect, frame: &mut Frame<'_>) {
        let w = (area.width * 3 / 5).min(80);
        let h = (area.height / 2).max(8);
        let x = area.x + (area.width.saturating_sub(w)) / 2;
        let y = area.y + (area.height.saturating_sub(h)) / 2;
        let rect = Rect::new(x, y, w, h);
        Clear.render(rect, frame.buffer_mut());
        let mode = if self.ask_mode == 0 {
            "agent"
        } else {
            "google"
        };
        let block = Panel::new(&self.theme)
            .title(format!(" Ask [{mode}] · Tab:mode · Enter:go · Esc:close "))
            .into_block();
        let inner = block.inner(rect);
        block.render(rect, frame.buffer_mut());
        let mut lines: Vec<Line<'static>> = vec![Line::from(self.ask_input.clone())];
        if self.ask_busy {
            lines.push(Line::styled(
                "  … waiting for zeroclaw",
                self.theme.muted_style(),
            ));
        }
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }
}
