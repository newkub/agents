//! Mouse zone registration + legacy click path. Split from `mouse.rs`.

use ratatui::layout::Rect;

use super::app::{FilesTuiApp, Focus, View};
use super::state::{MouseZone, ZoneKind};

/// Register click/scroll zones for a view's panels — called from render.
impl FilesTuiApp {
    /// Two-panel layout: both sides get Item zones (row 0 = first inner line).
    pub(crate) fn zones2(&mut self, a: Rect, b: Rect) {
        self.push_item(a, 0);
        self.push_item(b, 1);
    }

    /// Three-panel layout — `mid_item` true makes the middle an Item zone.
    pub(crate) fn zones3(&mut self, a: Rect, b: Rect, c: Rect, mid_item: bool) {
        self.push_item(a, 0);
        if mid_item {
            self.push_item(b, 1);
        } else {
            self.mouse_zones.push(MouseZone {
                area: b,
                kind: ZoneKind::Panel(1),
            });
        }
        self.push_item(c, 2);
    }

    fn push_item(&mut self, area: Rect, panel: u8) {
        let content = Rect::new(
            area.x,
            area.y + 1,
            area.width,
            area.height.saturating_sub(2),
        );
        self.mouse_zones.push(MouseZone {
            area,
            kind: ZoneKind::Item { panel, content },
        });
    }

    /// Pre-zone Files click handling (panes.tree/list/preview).
    pub(crate) fn legacy_click(&mut self, col: u16, row: u16) {
        if self.view != View::Files {
            return;
        }
        if let Some(area) = self.panes.tree {
            if contains(area, col, row) {
                self.focus = Focus::Tree;
                self.refresh_tree_rows();
                let rel = row.saturating_sub(area.y + 1) as usize;
                self.tree_sel = rel.min(self.tree_rows.len().saturating_sub(1));
                return;
            }
        }
        if let Some(area) = self.panes.list {
            if contains(area, col, row) {
                self.focus = Focus::List;
                let rel = row.saturating_sub(area.y + 1) as usize;
                let visible = self.uc.visible();
                if let Some((_, idx)) = visible.get(self.list_scroll + rel) {
                    self.uc.select_index(*idx);
                }
                return;
            }
        }
        if let Some(area) = self.panes.preview {
            if contains(area, col, row) {
                self.focus = Focus::Preview;
            }
        }
    }
}

pub(crate) const fn contains(area: Rect, col: u16, row: u16) -> bool {
    col >= area.x && col < area.x + area.width && row >= area.y && row < area.y + area.height
}
