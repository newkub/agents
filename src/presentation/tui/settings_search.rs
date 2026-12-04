//! Settings `/` search — filter options across all categories and
//! jump straight to a match.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui_ui::toast::ToastLevel;

use super::app::FilesTuiApp;
use super::settings::SIDEBAR;
use super::theme::selection_bg;

impl FilesTuiApp {
    /// All option-bearing categories flattened to `(cat, sel)` pairs
    /// matching the current `input` query (empty = all).
    pub(crate) fn setting_matches(&self) -> Vec<(usize, usize)> {
        let q = self.input.trim().to_lowercase();
        let rows = self.settings.rows();
        let mut out = Vec::new();
        for (cat, entry) in SIDEBAR.iter().enumerate() {
            if !(0..=4).contains(&entry.2) {
                continue;
            }
            for (sel, key) in super::settings::cat_keys(cat).iter().enumerate() {
                let label = rows
                    .iter()
                    .find(|(k, _, _)| k == key)
                    .map(|(_, l, _)| l.clone())
                    .unwrap_or_else(|| (*key).to_string());
                if q.is_empty()
                    || key.to_lowercase().contains(&q)
                    || label.to_lowercase().contains(&q)
                {
                    out.push((cat, sel));
                }
            }
        }
        out
    }

    /// Keys while `/` search is active.
    pub(crate) fn setting_search_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc | KeyCode::Enter => {
                if key.code == KeyCode::Enter {
                    self.setting_search_jump();
                }
                self.setting_search = false;
                self.input.clear();
                self.setting_search_sel = 0;
            }
            KeyCode::Up => {
                self.setting_search_sel = self.setting_search_sel.saturating_sub(1);
            }
            KeyCode::Down => {
                let n = self.setting_matches().len();
                self.setting_search_sel = (self.setting_search_sel + 1).min(n.saturating_sub(1));
            }
            KeyCode::Backspace => {
                self.input.pop();
                self.setting_search_sel = 0;
            }
            KeyCode::Char(c) => {
                self.input.push(c);
                self.setting_search_sel = 0;
            }
            _ => {}
        }
    }

    /// Enter — jump to the highlighted match.
    fn setting_search_jump(&mut self) {
        let Some(&(cat, sel)) = self.setting_matches().get(self.setting_search_sel) else {
            return;
        };
        self.setting_cat = cat;
        self.setting_sel = sel;
        self.setting_focus = 1;
        self.toast("setting found", ToastLevel::Info);
    }

    /// Rendered match list for the options panel while searching.
    pub(crate) fn setting_search_lines(&self) -> Vec<Line<'static>> {
        let matches = self.setting_matches();
        let rows = self.settings.rows();
        let mut lines = vec![Line::styled(
            format!(" /{} — {} match(es)", self.input, matches.len()),
            self.theme.primary_style().add_modifier(Modifier::BOLD),
        )];
        if matches.is_empty() {
            lines.push(Line::styled("  (no matches)", self.theme.muted_style()));
            return lines;
        }
        for (i, (cat, sel)) in matches.iter().take(30).enumerate() {
            let key = super::settings::cat_keys(*cat)[*sel];
            let (label, val) = rows
                .iter()
                .find(|(k, _, _)| k.as_str() == key)
                .map(|(_, l, v)| (l.clone(), v.clone()))
                .unwrap_or_else(|| (key.to_string(), "?".into()));
            let sel_style = if i == self.setting_search_sel.min(matches.len() - 1) {
                Style::new().bg(selection_bg())
            } else {
                self.theme.fg_style()
            };
            lines.push(Line::from(vec![
                Span::styled("  ", self.theme.fg_style()),
                Span::styled(
                    format!("{:<10} ", SIDEBAR[*cat].1),
                    self.theme.muted_style(),
                ),
                Span::styled(format!("{label:<30}"), sel_style),
                Span::styled(val, self.theme.info_style()),
            ]));
        }
        lines
    }
}
