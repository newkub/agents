//! File-type icons — Nerd Font glyphs (private-use codepoints).
//!
//! No icon crate needed: the glyphs live in the *terminal font*, we just
//! emit the codepoint. Requires a Nerd Font (e.g. JetBrainsMono Nerd Font);
//! terminals without it show fallback boxes.

use std::path::Path;

use ratatui::style::Color;
use ratatui_ui::Theme;

/// Icon for a directory row.
pub const DIR: &str = "\u{f07b}"; // nf-fa-folder
/// Generic file fallback.
pub const FILE: &str = "\u{f016}"; // nf-fa-file
/// Symlink.
pub const LINK: &str = "\u{f0c1}"; // nf-fa-link

/// Active icon set — `ui.icons` setting: `nerd` (default) | `mdi` | `ascii`.
static ICON_SET: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Set the icon set once at startup from settings.
pub fn set_icon_set(mode: &str) {
    let _ = ICON_SET.set(mode.to_string());
}

fn icon_mode() -> &'static str {
    ICON_SET.get().map(String::as_str).unwrap_or("nerd")
}

/// Folder glyph for the active set.
pub fn dir_icon() -> &'static str {
    match icon_mode() {
        "none" => " ",
        "ascii" => "[.]",
        "mdi" => "\u{e2c7}",
        _ => DIR,
    }
}

/// Icon for `name` — extension match first, then kind hints.
#[must_use]
pub fn icon_for(name: &str, is_dir: bool, is_link: bool) -> &'static str {
    if icon_mode() == "none" {
        return " ";
    }
    match icon_mode() {
        "ascii" => return ascii_icon(name, is_dir, is_link),
        "mdi" => return mdi_icon(name, is_dir, is_link),
        _ => {}
    }
    if is_dir {
        return DIR;
    }
    if is_link {
        return LINK;
    }
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "rs" => "\u{e7a8}",                         // nf-seti-rust
        "toml" | "lock" => "\u{e6b7}",              // nf-seti-toml
        "json" | "jsonc" => "\u{e6b8}",             // nf-seti-json
        "md" | "markdown" => "\u{f48a}",            // nf-oct-markdown
        "py" => "\u{e606}",                         // nf-seti-python
        "js" | "jsx" | "mjs" | "cjs" => "\u{e74e}", // nf-seti-javascript
        "ts" | "tsx" => "\u{e628}",                 // nf-seti-typescript
        "go" => "\u{e626}",                         // nf-seti-go
        "c" | "h" => "\u{e61e}",                    // nf-seti-c
        "cpp" | "cc" | "cxx" | "hpp" => "\u{e61d}", // nf-seti-cpp
        "sh" | "bash" | "zsh" => "\u{f489}",        // nf-oct-terminal
        "yml" | "yaml" => "\u{e618}",               // nf-seti-yaml
        "html" | "htm" => "\u{e60e}",               // nf-seti-html
        "css" | "scss" | "less" => "\u{e61b}",      // nf-seti-css
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" => "\u{f1c5}", // nf-fa-file-image-o
        "zip" | "tar" | "gz" | "7z" | "rar" | "bz2" | "xz" => "\u{f1c6}", // nf-fa-file-archive-o
        "pdf" => "\u{f1c1}",                        // nf-fa-file-pdf-o
        "exe" | "dll" | "so" | "dylib" | "bin" => "\u{f17c}", // nf-fa-cog
        "mp3" | "wav" | "ogg" | "flac" => "\u{f001}", // nf-fa-music
        "mp4" | "mkv" | "avi" | "mov" | "webm" => "\u{f03d}", // nf-fa-film
        "git" | "gitignore" | "gitattributes" => "\u{e702}", // nf-dev-git
        "lua" => "\u{e620}",                        // nf-seti-lua
        "sql" => "\u{e625}",                        // nf-seti-sql
        "rb" => "\u{e739}",                         // nf-seti-ruby
        "java" => "\u{e738}",                       // nf-seti-java
        "kt" | "kts" => "\u{e634}",                 // nf-seti-kotlin
        "swift" => "\u{e755}",                      // nf-seti-swift
        "php" => "\u{e608}",                        // nf-seti-php
        "env" | "cfg" | "conf" | "ini" | "editorconfig" => "\u{f023}", // nf-fa-cog? settings
        _ => FILE,
    }
}

/// Accent color for an icon — per file family, theme-aware.
#[must_use]
pub fn icon_color(name: &str, is_dir: bool, is_link: bool, theme: &Theme) -> Color {
    if is_dir {
        return super::theme::dir_color();
    }
    if is_link {
        return theme.info;
    }
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        // code — accent blue
        "rs" | "toml" | "lock" | "py" | "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "go"
        | "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "sh" | "bash" | "zsh" | "lua" | "sql"
        | "rb" | "java" | "kt" | "kts" | "swift" | "php" | "html" | "htm" | "css" | "scss"
        | "less" => theme.primary,
        // docs/markup — cyan
        "md" | "markdown" | "mdx" => theme.info,
        // data/config — yellow
        "json" | "jsonc" | "yml" | "yaml" | "env" | "cfg" | "conf" | "ini" | "editorconfig" => {
            theme.warning
        }
        // media — orange-ish warning
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "mp3" | "wav" | "ogg"
        | "flac" | "mp4" | "mkv" | "avi" | "mov" | "webm" => theme.warning,
        // archives/binaries — muted
        "zip" | "tar" | "gz" | "7z" | "rar" | "bz2" | "xz" | "exe" | "dll" | "so" | "dylib"
        | "bin" | "pdf" => theme.muted,
        _ => theme.fg,
    }
}

/// ASCII-safe icons — render in any terminal/font.
fn ascii_icon(name: &str, is_dir: bool, is_link: bool) -> &'static str {
    if is_dir {
        return "[.]";
    }
    if is_link {
        return "->";
    }
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "rs" | "c" | "cpp" | "h" | "hpp" | "go" | "java" | "kt" | "swift" | "lua" | "sql" => "</>",
        "py" | "rb" | "js" | "jsx" | "ts" | "tsx" | "sh" | "bash" | "zsh" => "{}",
        "json" | "jsonc" | "toml" | "yml" | "yaml" | "lock" => "=",
        "md" | "markdown" | "txt" => "T",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" => "IMG",
        "zip" | "tar" | "gz" | "7z" | "rar" => "ZIP",
        "mp3" | "wav" | "ogg" | "flac" => "AUD",
        "mp4" | "mkv" | "avi" | "mov" | "webm" => "VID",
        "pdf" => "PDF",
        _ => "|",
    }
}

/// Material Icons glyphs — same font family as the tab bar.
fn mdi_icon(name: &str, is_dir: bool, is_link: bool) -> &'static str {
    if is_dir {
        return "\u{e2c7}"; // folder
    }
    if is_link {
        return "\u{e157}"; // link
    }
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" => "\u{e3f4}",
        "zip" | "tar" | "gz" | "7z" | "rar" | "bz2" | "xz" => "\u{e152}",
        "mp3" | "wav" | "ogg" | "flac" => "\u{e310}",
        "mp4" | "mkv" | "avi" | "mov" | "webm" => "\u{e04b}",
        "pdf" => "\u{e241}",
        "exe" | "dll" | "so" | "dylib" | "bin" => "\u{e90f}",
        "rs" | "c" | "cpp" | "h" | "hpp" | "go" | "java" | "kt" | "swift" | "lua" | "sql" => {
            "\u{e86f}"
        }
        "json" | "jsonc" | "toml" | "yml" | "yaml" | "lock" => "\u{e873}",
        "md" | "markdown" | "txt" => "\u{e3c9}",
        "git" | "gitignore" | "gitattributes" => "\u{e128}",
        _ => "\u{e873}",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_types() {
        assert_eq!(icon_for("main.rs", false, false), "\u{e7a8}");
        assert_eq!(icon_for("src", true, false), DIR);
        assert_eq!(icon_for("link", false, true), LINK);
        assert_eq!(icon_for("x.unknown", false, false), FILE);
    }
}
