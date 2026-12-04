//! Ratatui renderer for `wrikka_terminal_sdk::emulator` snapshots — the
//! `RowSnapshot`/`CellSnapshot` grid painted into a `ratatui::buffer::Buffer`.
//! Presentation-only: no PTY, no events; feed it `Emulator::snapshot()` rows.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use wrikka_terminal_sdk::emulator::{Color as TermColor, RowSnapshot, StyleFlags};

/// Paint `rows` (viewport order, top to bottom) into `area` of `buf`.
/// `cursor` is `(row, col)` within the painted viewport — the same space
/// `Emulator::cursor()` reports. Cells outside `area` are clipped.
pub fn render_snapshot(
    buf: &mut Buffer,
    area: Rect,
    rows: &[RowSnapshot],
    cursor: Option<(u16, u16)>,
) {
    for (row_idx, row) in rows.iter().enumerate() {
        let y = area.y.saturating_add(row_idx as u16);
        if y >= area.bottom() {
            break;
        }
        for (col_idx, cell) in row.cells.iter().enumerate() {
            let x = area.x.saturating_add(col_idx as u16);
            if x >= area.right() {
                break;
            }
            let Some(target) = buf.cell_mut((x, y)) else {
                continue;
            };
            paint_cell(
                target,
                cell,
                cursor == Some((row_idx as u16, col_idx as u16)),
            );
        }
    }
}

fn paint_cell(
    target: &mut ratatui::buffer::Cell,
    cell: &wrikka_terminal_sdk::emulator::CellSnapshot,
    is_cursor: bool,
) {
    let (fg, bg) = resolve_colors(cell);
    target.set_fg(fg).set_bg(bg);

    let style = Style::default()
        .add_modifier(modifiers_of(&cell.style))
        .add_modifier(if is_cursor {
            Modifier::REVERSED
        } else {
            Modifier::empty()
        });
    target.set_style(style);

    if cell.spacer {
        // Wide-char continuation: ratatui's convention is an empty symbol.
        target.set_symbol("");
    } else if cell.style.hidden {
        target.set_symbol(" ");
    } else {
        let mut buf = [0u8; 4];
        target.set_symbol(cell.c.encode_utf8(&mut buf));
    }
}

/// Resolve snapshot colors to ratatui colors. `Default` and the special
/// named slots (Foreground/Background/Cursor) mean "terminal default".
fn resolve_colors(cell: &wrikka_terminal_sdk::emulator::CellSnapshot) -> (Color, Color) {
    let mut fg = to_color(cell.fg);
    let mut bg = to_color(cell.bg);
    if cell.style.inverse {
        std::mem::swap(&mut fg, &mut bg);
    }
    (fg, bg)
}

fn to_color(color: TermColor) -> Color {
    match color.to_rgb() {
        Some((r, g, b)) => Color::Rgb(r, g, b),
        None => Color::Reset,
    }
}

fn modifiers_of(style: &StyleFlags) -> Modifier {
    let mut m = Modifier::empty();
    if style.bold {
        m |= Modifier::BOLD;
    }
    if style.dim {
        m |= Modifier::DIM;
    }
    if style.italic {
        m |= Modifier::ITALIC;
    }
    if style.underline {
        m |= Modifier::UNDERLINED;
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect;
    use wrikka_terminal_sdk::emulator::Emulator;

    fn buf_with(rows: &[RowSnapshot], cursor: Option<(u16, u16)>) -> Buffer {
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        render_snapshot(&mut buf, area, rows, cursor);
        buf
    }

    #[test]
    fn plain_text_lands_in_cells() {
        let mut emu = Emulator::new(80, 24);
        emu.feed(b"hi");
        let rows = emu.snapshot();
        let buf = buf_with(&rows, None);
        assert_eq!(buf[(0, 0)].symbol(), "h");
        assert_eq!(buf[(1, 0)].symbol(), "i");
    }

    #[test]
    fn sgr_color_maps_to_rgb() {
        let mut emu = Emulator::new(80, 24);
        emu.feed(b"\x1b[31mred");
        let rows = emu.snapshot();
        let buf = buf_with(&rows, None);
        // NamedColor::Red (1) → xterm palette (205, 0, 0).
        assert_eq!(buf[(0, 0)].fg, Color::Rgb(0xcd, 0x00, 0x00));
    }

    #[test]
    fn cursor_gets_reversed_modifier() {
        let mut emu = Emulator::new(80, 24);
        emu.feed(b"ab");
        let rows = emu.snapshot();
        let buf = buf_with(&rows, Some((0, 2)));
        assert!(buf[(2, 0)].modifier.contains(Modifier::REVERSED));
        assert!(!buf[(0, 0)].modifier.contains(Modifier::REVERSED));
    }

    #[test]
    fn wide_char_marks_spacer_cell() {
        let mut emu = Emulator::new(80, 24);
        emu.feed("a\u{754c}b".as_bytes());
        let rows = emu.snapshot();
        let buf = buf_with(&rows, None);
        assert_eq!(buf[(0, 0)].symbol(), "a");
        assert_eq!(buf[(1, 0)].symbol(), "\u{754c}");
        assert_eq!(buf[(2, 0)].symbol(), "");
        assert_eq!(buf[(3, 0)].symbol(), "b");
    }
}
