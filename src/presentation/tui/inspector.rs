//! Right-hand inspector pane — per-file-type navigation/details:
//! markdown → heading outline, json → top-level keys, code → symbols,
//! everything else → file info. Extractors live in `outline.rs`.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};
use ratatui::Frame;
use ratatui_ui::{Panel, Theme};

use crate::application::ports::Preview;
use crate::domain::models::{FileEntry, FileKind};
use crate::domain::operations::format_size;

use super::app::FilesTuiApp;
use super::outline::{code_symbols, json_keys, md_outline};
use super::theme::dir_color;

impl FilesTuiApp {
    /// Draw the inspector pane for the selected entry.
    pub(crate) fn render_inspector(&self, area: Rect, frame: &mut Frame<'_>) {
        let entry = self.uc.selected_entry().cloned();
        let tab = ["info", "deps", "git"][self.insp_tab.min(2)];
        let title = entry
            .as_ref()
            .map(|e| format!(" Inspect [{tab}] — {} ", e.name))
            .unwrap_or_else(|| format!(" Inspect [{tab}] "));
        let block = Panel::new(&self.theme).title(title).into_block();
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());

        let Some(entry) = entry else {
            Paragraph::new("(no selection)")
                .style(Style::new().fg(self.theme.muted))
                .render(inner, frame.buffer_mut());
            return;
        };
        let lines = match self.insp_tab {
            1 => self.deps_lines(),
            2 => self.git_lines(&entry),
            _ => self.inspector_lines(&entry),
        };
        Paragraph::new(ratatui::text::Text::from(lines)).render(inner, frame.buffer_mut());
    }

    /// Dependencies tab — project deps from config files.
    fn deps_lines(&self) -> Vec<Line<'static>> {
        let mut out = vec![Line::styled(
            format!(" {} deps ", self.deps().len()),
            self.theme.primary_style(),
        )];
        for (n, v) in self.deps().iter().take(200) {
            out.push(Line::from(vec![
                ratatui::text::Span::styled(format!("  {n:<28}"), self.theme.fg_style()),
                ratatui::text::Span::styled(v.clone(), self.theme.muted_style()),
            ]));
        }
        out
    }

    /// Git tab — status badge + detail for the selected file.
    fn git_lines(&self, entry: &FileEntry) -> Vec<Line<'static>> {
        let mut out = vec![];
        if let Some(g) = self.file_git.get(&entry.path) {
            out.push(Line::styled(
                format!(" status: {}{}", g.x, g.y),
                self.theme.warning_style(),
            ));
        } else {
            out.push(Line::styled(" status: clean", self.theme.muted_style()));
        }
        if let Some((hist, stat, contrib)) = &self.file_git_detail {
            out.push(Line::styled(
                format!(" diff: {stat}"),
                self.theme.info_style(),
            ));
            for h in hist.iter().take(5) {
                out.push(Line::styled(format!("  {h}"), self.theme.muted_style()));
            }
            for c in contrib.iter().take(3) {
                out.push(Line::styled(format!("  @{c}"), self.theme.info_style()));
            }
        }
        if !self.file_blame.is_empty() {
            out.push(Line::raw(""));
            out.push(Line::styled(" blame", self.theme.primary_style()));
            for b in self.file_blame.iter().take(40) {
                out.push(Line::styled(format!("  {b}"), self.theme.muted_style()));
            }
            if self.file_blame.len() > 40 {
                out.push(Line::styled(
                    format!("  … {} more", self.file_blame.len() - 40),
                    self.theme.muted_style(),
                ));
            }
        }
        out
    }

    fn inspector_lines(&self, entry: &FileEntry) -> Vec<Line<'static>> {
        let mut out = vec![
            info_row(&self.theme, "kind", kind_label(entry).to_string()),
            info_row(&self.theme, "size", format_size(entry.size)),
        ];
        if let Some(m) = entry.modified {
            let stamp = chrono::DateTime::<chrono::Local>::from(m)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string();
            out.push(info_row(&self.theme, "modified", stamp));
        }
        out.push(info_row(
            &self.theme,
            "path",
            entry.path.display().to_string(),
        ));
        if entry.is_hidden {
            out.push(info_row(&self.theme, "hidden", "yes".into()));
        }
        // Git status of this file, when inside a repo.
        if let Some(mark) = self.file_git.get(&entry.path) {
            let label = if mark.is_untracked() {
                "untracked".to_string()
            } else {
                mark.badge()
            };
            out.push(info_row(&self.theme, "git", label));
        }
        if let Some((hist, stat, contrib)) = &self.file_git_detail {
            out.push(info_row(&self.theme, "diff", stat.clone()));
            for h in hist.iter().take(3) {
                out.push(Line::styled(format!("  {h}"), self.theme.muted_style()));
            }
            if !contrib.is_empty() {
                out.push(Line::styled("contributors", self.theme.muted_style()));
                for c in contrib.iter().take(3) {
                    out.push(Line::styled(format!("  {c}"), self.theme.info_style()));
                }
            }
        }
        out.push(Line::raw(""));

        // LSP diagnostics for this file (custom servers via .tui.toml).
        let diags = self.lsp.diagnostics(&entry.path);
        if !diags.is_empty() {
            out.push(section("Diagnostics"));
            for d in diags.iter().take(40) {
                let (label, color) = match d.severity {
                    1 => ("error", self.theme.error),
                    2 => ("warn ", self.theme.warning),
                    _ => ("info ", self.theme.info),
                };
                out.push(Line::from(vec![
                    Span::styled(format!("{} ", d.line + 1), self.theme.muted_style()),
                    Span::styled(format!("{label} "), Style::new().fg(color)),
                    Span::styled(d.message.clone(), self.theme.fg_style()),
                ]));
            }
            out.push(Line::raw(""));
        }

        let name = entry.name.to_lowercase();
        let ext = name.rsplit('.').next().unwrap_or("");
        match ext {
            "md" | "markdown" | "mdx" => {
                out.push(section("Outline"));
                if let Some(Preview::Text { lines, .. }) = text_of(&self.preview) {
                    let heads = md_outline(lines);
                    if heads.is_empty() {
                        out.push(muted(&self.theme, "(no headings)"));
                    }
                    for (level, text) in heads.iter().take(80) {
                        out.push(Line::from(vec![
                            Span::styled(
                                format!("{} ", "#".repeat(*level)),
                                Style::new().fg(dir_color()),
                            ),
                            Span::styled(text.clone(), self.theme.fg_style()),
                        ]));
                    }
                }
            }
            "json" | "jsonc" => {
                out.push(section("Keys"));
                if let Some(Preview::Text { lines, .. }) = text_of(&self.preview) {
                    let keys = json_keys(&lines.join("\n"));
                    if keys.is_empty() {
                        out.push(muted(&self.theme, "(no top-level keys)"));
                    }
                    for k in keys {
                        out.push(Line::from(vec![
                            Span::styled("• ", self.theme.primary_style()),
                            Span::styled(k, self.theme.info_style()),
                        ]));
                    }
                }
            }
            "rs" | "toml" | "py" | "js" | "ts" | "go" | "c" | "cpp" | "h" | "java" | "kt" => {
                out.push(section("Symbols"));
                if let Some(Preview::Text { lines, .. }) = text_of(&self.preview) {
                    let syms = code_symbols(lines);
                    if syms.is_empty() {
                        out.push(muted(&self.theme, "(no symbols found)"));
                    }
                    for (kind, sym) in syms.iter().take(60) {
                        out.push(Line::from(vec![
                            Span::styled(format!("{kind:<8}"), self.theme.primary_style()),
                            Span::styled(sym.clone(), self.theme.fg_style()),
                        ]));
                    }
                }
            }
            _ => {}
        }
        out
    }
}

fn text_of(preview: &Option<Preview>) -> Option<&Preview> {
    preview
        .as_ref()
        .filter(|p| matches!(p, Preview::Text { .. }))
}

fn kind_label(entry: &FileEntry) -> &'static str {
    match entry.kind {
        FileKind::Dir => "directory",
        FileKind::Symlink => "symlink",
        FileKind::File => "file",
        FileKind::Other => "other",
    }
}

fn info_row(theme: &Theme, k: &str, v: String) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{k:<10}"), theme.muted_style()),
        Span::styled(v, theme.fg_style()),
    ])
}

fn section(title: &str) -> Line<'static> {
    Line::styled(
        format!("── {title} ──"),
        Style::new().add_modifier(Modifier::BOLD),
    )
}

fn muted(theme: &Theme, s: &str) -> Line<'static> {
    Line::styled(s.to_string(), theme.muted_style())
}
