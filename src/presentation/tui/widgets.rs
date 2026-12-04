//! Row/line builders shared by the render pass — pure functions over
//! domain types + [`Theme`], returning owned `'static` ratatui text.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui_ui::Theme;

use crate::application::ports::Preview;
use crate::domain::git::GitFileStatus;
use crate::domain::models::{FileEntry, FileKind};
use crate::domain::operations::{format_relative, format_size, name_suffix};

use super::icons::{icon_color, icon_for};
use super::theme::{dir_color, selection_bg};

/// Build the styled line for one file-list row.
///
/// Columns: icon · name (+kind suffix) · git badge · size · modified · marker.
#[must_use]
pub fn file_row(
    entry: &FileEntry,
    selected: bool,
    git_mark: Option<&GitFileStatus>,
    theme: &Theme,
    width: u16,
) -> Line<'static> {
    file_row_marked(entry, selected, git_mark, false, theme, width)
}

/// `file_row` + bulk-select mark indicator (`◆` prefix when marked).
pub fn file_row_marked(
    entry: &FileEntry,
    selected: bool,
    git_mark: Option<&GitFileStatus>,
    marked: bool,
    theme: &Theme,
    width: u16,
) -> Line<'static> {
    let mut spans = vec![];
    if marked {
        spans.push(Span::styled("◆ ", Style::new().fg(theme.warning)));
    }
    let name = format!("{}{}", entry.name, name_suffix(entry));
    let mut name_style = name_style(entry, theme);
    if let Some(mark) = git_mark {
        let tint = if mark.is_untracked() {
            theme.info
        } else if mark.is_staged() {
            theme.success
        } else {
            theme.warning
        };
        if entry.kind == FileKind::File {
            name_style = name_style.fg(tint);
        }
    }
    let is_dir = entry.kind == FileKind::Dir;
    let is_link = entry.kind == FileKind::Symlink;
    let icon = icon_for(&entry.name, is_dir, is_link);
    let icon_hue = icon_color(&entry.name, is_dir, is_link, theme);
    spans.push(Span::styled(format!("{icon} "), Style::new().fg(icon_hue)));
    spans.push(Span::styled(name, name_style));

    if let Some(mark) = git_mark {
        let (badge, color) = git_badge(mark, theme);
        spans.push(Span::styled(format!(" {badge}"), Style::new().fg(color)));
    }
    // meta (size + mtime) right-aligned, dimmed — compact file info
    let mut meta = String::new();
    if entry.kind != FileKind::Dir {
        meta.push_str(&format_size(entry.size).to_string());
    }
    if let Some(mtime) = entry.modified {
        if !meta.is_empty() {
            meta.push_str("  ");
        }
        meta.push_str(&format_relative(mtime));
    }
    if entry.is_hidden {
        meta.push_str(" ·");
    }
    if !meta.is_empty() {
        let used: usize = spans
            .iter()
            .map(|s| unicode_width::UnicodeWidthStr::width(s.content.as_ref()))
            .sum();
        let pad = (width as usize).saturating_sub(used + meta.len() + 2);
        spans.push(Span::raw(" ".repeat(pad)));
        spans.push(Span::styled(
            meta,
            theme.muted_style().add_modifier(Modifier::DIM),
        ));
    }

    if selected {
        for span in &mut spans {
            span.style = span.style.bg(selection_bg());
        }
    }
    Line::from(spans)
}

/// Compact git badge for a file row: `M`/`A`/`D`/`R`/`?` colored by state.
fn git_badge(mark: &GitFileStatus, theme: &Theme) -> (String, ratatui::style::Color) {
    if mark.is_untracked() {
        return ("?".into(), theme.info);
    }
    let ch = if mark.is_staged() { mark.x } else { mark.y };
    let color = if mark.is_staged() {
        theme.success
    } else {
        theme.warning
    };
    (ch.to_string(), color)
}

fn name_style(entry: &FileEntry, theme: &Theme) -> Style {
    let base = match entry.kind {
        FileKind::Dir => Style::new().fg(dir_color()).add_modifier(Modifier::BOLD),
        FileKind::Symlink => theme.info_style(),
        FileKind::File if entry.is_hidden => theme.muted_style(),
        _ => theme.fg_style(),
    };
    if entry.is_hidden && entry.kind == FileKind::Dir {
        base.add_modifier(Modifier::DIM)
    } else {
        base
    }
}

/// Build the styled line for one tree row.
#[must_use]
pub fn tree_row(
    name: &str,
    depth: usize,
    expanded: bool,
    is_cwd: bool,
    selected: bool,
    git: Option<&crate::domain::git::GitFileStatus>,
    theme: &Theme,
) -> Line<'static> {
    let marker = if expanded { "▾ " } else { "▸ " };
    let indent = "  ".repeat(depth);
    let mut style = Style::new().fg(dir_color());
    if is_cwd {
        style = style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED);
    }
    if selected {
        style = style.bg(selection_bg());
    }
    if let Some(g) = git {
        style = style.fg(match g.y {
            '?' => ratatui::style::Color::Cyan,
            'M' | 'D' | 'T' => ratatui::style::Color::Yellow,
            _ if g.x != ' ' && g.x != '?' => ratatui::style::Color::Green,
            _ => dir_color(),
        });
    }
    Line::from(vec![
        Span::styled(format!("{indent}{marker}"), theme.muted_style()),
        Span::styled(name.to_string(), style),
    ])
}

/// Meta + content lines for the preview pane.
#[must_use]
pub fn preview_lines(
    entry: Option<&FileEntry>,
    preview: Option<&Preview>,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let mut lines = vec![];
    let Some(entry) = entry else {
        lines.push(Line::styled("No selection", theme.muted_style()));
        return lines;
    };
    lines.push(Line::from(vec![Span::styled(
        entry.path.display().to_string(),
        theme.info_style(),
    )]));
    lines.push(Line::raw(""));
    match preview {
        Some(Preview::Dir { entries, children }) => {
            lines.push(Line::styled(
                format!("Directory — {entries} entries"),
                theme.muted_style(),
            ));
            lines.push(Line::raw(""));
            for name in children.iter().take(120) {
                let is_dir = name.ends_with('/');
                let icon = icon_for(name, is_dir, false);
                let hue = icon_color(name, is_dir, false, theme);
                lines.push(Line::from(vec![
                    Span::styled(format!("{icon} "), Style::new().fg(hue)),
                    Span::styled(name.clone(), theme.fg_style()),
                ]));
            }
            if *entries > children.len() {
                lines.push(Line::styled(
                    format!("… {} more", entries - children.len()),
                    theme.muted_style(),
                ));
            }
        }
        Some(Preview::Image {
            width,
            height,
            bytes,
        }) => {
            lines.push(Line::styled(
                format!("Image — {width}×{height}px · {}", format_size(*bytes)),
                theme.muted_style(),
            ));
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                "(image rendering not supported in this build)",
                theme.muted_style(),
            ));
        }
        Some(Preview::Binary { bytes }) => {
            lines.push(Line::styled(
                format!("Binary file — {}", format_size(*bytes)),
                theme.muted_style(),
            ));
        }
        Some(Preview::Text {
            lines: text,
            truncated,
            is_markdown,
        }) => {
            if *is_markdown {
                lines.push(Line::styled("Markdown", theme.muted_style()));
            }
            for l in text.iter().take(400) {
                lines.push(Line::raw(l.clone()));
            }
            if *truncated {
                lines.push(Line::styled("… (truncated)", theme.muted_style()));
            }
        }
        Some(Preview::Unsupported) | None => {
            lines.push(Line::styled("Nothing to preview", theme.muted_style()));
        }
    }
    lines
}
