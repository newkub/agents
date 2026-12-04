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

/// Directory accent — soft blue `#539bf5` desaturated toward purple `#b392f0`.
#[must_use]
pub fn dir_color() -> Color {
    rgb(0xb3, 0x92, 0xf0)
}

/// HSL → sRGB kept for tests/compat.
#[must_use]
pub fn hsl(h: f32, s: f32, l: f32) -> Color {
    let s = s.clamp(0.0, 100.0) / 100.0;
    let l = l.clamp(0.0, 100.0) / 100.0;
    let c = (1.0 - 2.0f32.mul_add(l, -1.0).abs()) * s;
    let hp = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match hp as u8 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to = |v: f32| (v + m).clamp(0.0, 1.0);
    Color::Rgb(
        (to(r1) * 255.0).round() as u8,
        (to(g1) * 255.0).round() as u8,
        (to(b1) * 255.0).round() as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_primaries_match_known_values() {
        assert_eq!(hsl(0.0, 100.0, 50.0), Color::Rgb(255, 0, 0));
        assert_eq!(hsl(120.0, 100.0, 50.0), Color::Rgb(0, 255, 0));
        assert_eq!(hsl(240.0, 100.0, 50.0), Color::Rgb(0, 0, 255));
    }

    #[test]
    fn github_theme_is_dark() {
        let t = github_dark_dimmed();
        assert_ne!(t.bg, t.fg);
        assert_eq!(t.bg, rgb(0x22, 0x27, 0x2e));
    }
}
