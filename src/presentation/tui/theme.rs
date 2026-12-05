//! GitHub Dark Dimmed theme — palette from github.com/docs (approx. sRGB).

use ratatui::style::Color;
use ratatui_ui::Theme;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

/// GitHub Dark Dimmed — bg `#22272e`, fg `#adbac7`, accents per docs spec.
#[must_use]
pub fn github_dark_dimmed() -> Theme {
    Theme {
        primary: rgb(0x53, 0x9b, 0xf5), // accent blue
        info: rgb(0x39, 0xc5, 0xcf),    // cyan
        success: rgb(0x57, 0xab, 0x5a), // green
        warning: rgb(0xe3, 0xb3, 0x41), // yellow
        error: rgb(0xe5, 0x53, 0x4b),   // red
        muted: rgb(0x76, 0x83, 0x90),
        border: rgb(0x44, 0x4c, 0x56),
        bg: rgb(0x22, 0x27, 0x2e),
        fg: rgb(0xad, 0xba, 0xc7),
    }
}

/// Selected-row background — lifted surface `#2d333b`.
#[must_use]
pub fn selection_bg() -> Color {
    rgb(0x2d, 0x33, 0x3b)
}
