//! Settings rendering — grouped sidebar | option/info panel
//! (split from `settings.rs`).

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::Panel;

use super::app::FilesTuiApp;
use super::settings::SIDEBAR;
use super::theme::selection_bg;

impl FilesTuiApp {
    /// Draw Settings — grouped sidebar | option/info panel.
    pub(crate) fn render_settings(&mut self, area: Rect, frame: &mut Frame<'_>) {
        let h = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(18), Constraint::Min(0)])
            .split(area);
        self.zones2(h[0], h[1]);
        let sb_focus = self.setting_focus == 0;
        let block = Panel::new(&self.theme)
            .title(if sb_focus {
                " Settings ● "
            } else {
                " Settings "
            })
            .into_block();
        let inner = block.inner(h[0]);
        block.render(h[0], frame.buffer_mut());
        let mut lines: Vec<Line<'static>> = vec![];
        let mut last_group = "";
        for (i, (g, name, _)) in SIDEBAR.iter().enumerate() {
            if *g != last_group {
                last_group = g;
                lines.push(Line::styled(
                    format!(" {g}"),
                    self.theme.primary_style().add_modifier(Modifier::BOLD),
                ));
            }
            let sel = i == self.setting_cat;
            let style = if sel && sb_focus {
                Style::new().bg(selection_bg()).add_modifier(Modifier::BOLD)
            } else if sel {
                self.theme.fg_style().add_modifier(Modifier::BOLD)
            } else {
                self.theme.fg_style()
            };
            lines.push(Line::from(vec![
                Span::styled("   ", self.theme.fg_style()),
                Span::styled(format!("{name} "), style),
            ]));
        }
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());

        let idx = self.setting_cat.min(SIDEBAR.len() - 1);
        let name = SIDEBAR[idx].1;
        let block = Panel::new(&self.theme)
            .title(if self.setting_search {
                format!(" /{} ", self.input)
            } else {
                format!(" {name} · Tab panel · / search · h/l change · r reset ")
            })
            .highlight(!sb_focus, &self.theme)
            .into_block();
        let inner = block.inner(h[1]);
        block.render(h[1], frame.buffer_mut());
        let mut lines = self.settings_info_lines(idx, sb_focus);
        if self.setting_search {
            lines = self.setting_search_lines();
        }
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }
}
