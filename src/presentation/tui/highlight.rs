//! Syntax highlighting for the preview pane via `syntect`.
//!
//! Loaded once (`OnceLock`) — syntax definitions and the base16 dark theme
//! are embedded in the binary, no runtime file I/O.

use std::path::Path;
use std::sync::OnceLock;

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;

static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
static THEME: OnceLock<syntect::highlighting::Theme> = OnceLock::new();

fn syntaxes() -> &'static SyntaxSet {
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn theme() -> &'static syntect::highlighting::Theme {
    THEME.get_or_init(|| {
        [
            "InspiredGitHub",
            "base16-ocean.dark",
            "base16-eighties.dark",
            "Solarized (dark)",
        ]
        .iter()
        .find_map(|n| ThemeSet::load_defaults().themes.get(*n).cloned())
        .unwrap_or_else(|| ThemeSet::load_defaults().themes["base16-ocean.dark"].clone())
    })
}

/// Highlight `lines` as `file_name`'s language.
///
/// Returns `None` when the extension maps to no known syntax (caller falls
/// back to plain text). Output is owned `'static` — safe to cache per
/// selection.
#[must_use]
pub fn highlight_code(file_name: &str, lines: &[String]) -> Option<Text<'static>> {
    let ext = Path::new(file_name).extension()?.to_str()?;
    let syntax = syntaxes().find_syntax_by_extension(ext)?;
    let mut hll = HighlightLines::new(syntax, theme());

    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let Ok(ranges) = hll.highlight_line(line, syntaxes()) else {
            out.push(Line::raw(line.clone()));
            continue;
        };
        let spans: Vec<Span<'static>> = ranges
            .into_iter()
            .map(|(style, text)| {
                let fg = style.foreground;
                let mut st = Style::new().fg(Color::Rgb(fg.r, fg.g, fg.b));
                if style
                    .font_style
                    .contains(syntect::highlighting::FontStyle::BOLD)
                {
                    st = st.add_modifier(Modifier::BOLD);
                }
                if style
                    .font_style
                    .contains(syntect::highlighting::FontStyle::ITALIC)
                {
                    st = st.add_modifier(Modifier::ITALIC);
                }
                Span::styled(text.to_string(), st)
            })
            .collect();
        out.push(Line::from(spans));
    }
    Some(Text::from(out))
}

/// Whether `file_name` has a known syntax for highlighting.
#[must_use]
pub fn has_syntax(file_name: &str) -> bool {
    Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| syntaxes().find_syntax_by_extension(ext).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_rust_and_skips_unknown() {
        let code = vec!["fn main() {}".to_string()];
        assert!(highlight_code("main.rs", &code).is_some());
        assert!(highlight_code("data.unknownext", &code).is_none());
        assert!(has_syntax("lib.rs"));
        assert!(!has_syntax("noext"));
    }
}
