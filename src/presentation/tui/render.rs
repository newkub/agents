//! Render pass — frame layout, chrome (header/status/hints/input), overlays.
//! Pane bodies live in `panes.rs`.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::{Breadcrumbs, StatusBar};

use super::app::{FilesTuiApp, Mode};
use super::meta;

impl FilesTuiApp {
    /// Draw the whole UI into `frame`.
    pub(crate) fn render(&mut self, frame: &mut Frame<'_>) {
        let area = frame.area();
        self.mouse_zones.clear();
        self.refresh_tree_rows();
        self.update_preview();

        let has_input = !matches!(
            self.mode,
            Mode::Normal | Mode::Palette | Mode::FilePick | Mode::TaskPick
        );
        let show_tabs = self.settings.get("ui.tab_bar", "on") == "on";
        // Footer defaults off — live info lives in Settings › Info.
        let show_footer = self.settings.get("ui.footer", "off") == "on";
        let mut v = Vec::new();
        if show_tabs {
            v.push(Constraint::Length(1)); // tab bar
        }
        v.push(Constraint::Length(1)); // header
        v.push(Constraint::Min(0));
        if has_input {
            v.push(Constraint::Length(1));
        }
        if show_footer {
            v.extend([Constraint::Length(1), Constraint::Length(1)]);
        }
        let cols = Layout::default()
            .direction(Direction::Vertical)
            .constraints(v)
            .split(area);

        let mut idx = 0;
        let tabs_area = show_tabs.then(|| {
            let a = cols[idx];
            idx += 1;
            a
        });
        let header = cols[idx];
        idx += 1;
        let body = cols[idx];
        idx += 1;
        let input_area = if has_input {
            let a = cols[idx];
            idx += 1;
            Some(a)
        } else {
            None
        };
        let (status_area, hint_area) = if show_footer {
            (Some(cols[idx]), Some(cols[idx + 1]))
        } else {
            (None, None)
        };

        if let Some(a) = tabs_area {
            self.render_tabs(a, frame);
        }
        self.render_header(header, frame);
        self.render_body(body, frame);
        if let Some(a) = input_area {
            self.render_input(a, frame);
        }
        if let Some(a) = status_area {
            self.render_status(a, frame);
        }
        if let Some(a) = hint_area {
            self.render_hint(a, frame);
        }
        self.render_overlays(area, frame);
    }

    fn render_tabs(&mut self, area: Rect, frame: &mut Frame<'_>) {
        // Icon glyphs — Material Icons / Nerd Font PUA (see AGENTS.md).
        const ICONS: [&str; 8] = [
            "\u{f07b}", // files — file-tree
            "\u{e0b6}", // git — source-branch
            "\u{f06c}", // agents — robot
            "\u{e85d}", // tasks — checkbox-marked
            "\u{e9f4}", // github — github
            "\u{f15c}", // notes — note-text
            "\u{e869}", // tools — toolbox
            "\u{e8b8}", // settings — cog
        ];
        let mut spans = vec![];
        let mut x = area.x;
        for (i, (view, name)) in meta::TABS.iter().enumerate() {
            if i > 0 {
                spans.push(ratatui::text::Span::styled("│", self.theme.muted_style()));
                x += 1;
            }
            let label = format!("{} {} {}", ICONS[i], i + 1, name);
            let w = (label.chars().count() + 2) as u16;
            let tab_area = Rect::new(x, area.y, w.min(area.right().saturating_sub(x)), 1);
            self.mouse_zones.push(super::state::MouseZone {
                area: tab_area,
                kind: super::state::ZoneKind::Tab(i),
            });
            let active = self.view == *view;
            spans.push(ratatui::text::Span::styled(
                format!(" {label} "),
                if active {
                    self.theme
                        .primary_style()
                        .add_modifier(ratatui::style::Modifier::BOLD)
                } else {
                    self.theme.muted_style()
                },
            ));
            x += w;
        }
        Paragraph::new(Line::from(spans)).render(area, frame.buffer_mut());
    }

    fn render_header(&self, area: Rect, frame: &mut Frame<'_>) {
        let crumbs = Breadcrumbs::new(&self.theme)
            .segments(meta::breadcrumb_segments(self.uc.cwd()))
            .separator(" › ");
        crumbs.render(area, frame.buffer_mut());
    }

    fn render_input(&self, area: Rect, frame: &mut Frame<'_>) {
        let prompt = match &self.mode {
            Mode::Filter => "/ ",
            Mode::Rename => "rename: ",
            Mode::BatchRename => "rename {name}/{stem}/{ext}/{n}: ",
            Mode::New(true) => "new dir: ",
            Mode::New(false) => "new file: ",
            Mode::GitCommit => "commit: ",
            Mode::AgentChat => "msg: ",
            Mode::TaskNew => "new: ",
            Mode::NoteNew => "note: ",
            _ => "",
        };
        let line = Line::from(vec![
            ratatui::text::Span::styled(prompt.to_string(), self.theme.primary_style()),
            ratatui::text::Span::raw(self.input.clone()),
            ratatui::text::Span::styled("█", self.theme.primary_style()),
        ]);
        Paragraph::new(line).render(area, frame.buffer_mut());
    }

    fn render_status(&self, area: Rect, frame: &mut Frame<'_>) {
        let visible = self.uc.visible().len();
        let total = self.uc.entries().len();
        let sort = meta::sort_label(self.uc.sort().by, self.uc.sort().order);
        let hidden = if self.uc.show_hidden() {
            ""
        } else {
            " · hidden off"
        };
        let clip = if self.uc.clipboard_len() > 0 {
            if self.uc.clipboard_cut() {
                " · cut"
            } else {
                " · yanked"
            }
        } else {
            ""
        };
        let left = Line::raw(format!(
            "{total} items ({visible} shown) · sort: {sort}{hidden}{clip}"
        ));
        let busy = self.agent_rx.is_some()
            || self.git_job_rx.is_some()
            || self.tools_rx.is_some()
            || self.gh_rx.is_some()
            || self.ask_busy;
        let spinner = if busy { "◌ " } else { "" };
        let approvals = if self.agent_approvals.is_empty() {
            String::new()
        } else {
            format!("⚑{} ", self.agent_approvals.len())
        };
        let right = Line::raw(format!("{spinner}{approvals}{}", self.uc.cwd().display()));
        StatusBar::new(left, &self.theme)
            .right(right)
            .render(area, frame.buffer_mut());
    }
    fn update_preview(&mut self) {
        let target = self.preview_target();
        let path = target.as_ref().map(|e| e.path.clone());
        if path == self.preview_path {
            return;
        }
        self.preview_path = path.clone();
        if let Some(p) = &path {
            if self.settings.get("lsp.enabled", "on") == "on" {
                self.lsp.open_file(p);
            }
            self.file_git_detail = self.compute_git_detail(p);
            self.file_blame = self.compute_blame(p);
        } else {
            self.file_git_detail = None;
            self.file_blame = Vec::new();
        }
        self.preview = target
            .as_ref()
            .map(|e| self.uc.preview_entry(e))
            .unwrap_or_else(|| self.uc.preview_selected())
            .ok();
        self.code_text = self.compute_code_text();
        self.preview_scroll = 0;
    }
}
