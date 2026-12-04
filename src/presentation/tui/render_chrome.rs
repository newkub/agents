//! Chrome overlays — footer hints + modal overlays.

use ratatui::layout::Rect;
use ratatui::Frame;
use ratatui_ui::{ConfirmDialog, Footer, HelpModal};

use super::app::{FilesTuiApp, Mode};
use super::meta;

impl FilesTuiApp {
    pub(crate) fn render_hint(&self, area: Rect, frame: &mut Frame<'_>) {
        use super::app::View;
        let items: Vec<(&str, &str)> = match self.view {
            View::Files => match self.focus {
                super::app::Focus::Tree => vec![
                    ("Tab", "pin/recent"),
                    ("m", "pin dir"),
                    ("Enter", "jump"),
                    ("j/k", "move"),
                    ("?", "help"),
                ],
                super::app::Focus::List => vec![
                    ("j/k", "move"),
                    ("l/h", "expand/out"),
                    ("e", "accordion"),
                    ("m", "pin"),
                    ("v/V", "mark"),
                    ("R", "batch rename"),
                    ("/", "filter"),
                    ("d", "trash"),
                    ("?", "help"),
                ],
                super::app::Focus::Preview => vec![
                    ("e", "edit"),
                    ("d", "diff"),
                    ("Tab", "focus"),
                    ("?", "help"),
                ],
                super::app::Focus::Inspector => {
                    vec![("Tab", "focus"), ("j/k", "scroll"), ("?", "help")]
                }
            },
            View::Git => vec![
                ("21-26", "sub-tabs"),
                ("Tab", "cycle"),
                ("space", "stage"),
                ("c", "commit"),
                ("P", "push"),
                ("R", "refresh"),
                ("?", "help"),
            ],
            View::Agents => vec![
                (",/.", "left tab"),
                ("-/=", "right tab"),
                ("Tab", "panel"),
                ("j/k", "navigate"),
                ("Enter", "file→@msg"),
                ("a", "send to AI"),
                ("i", "chat"),
                ("#", "tasks"),
                ("Ctrl+P", "pick file"),
                ("n", "session"),
                ("x", "cancel"),
                ("@", "mention"),
                ("?", "help"),
            ],
            View::Tasks => vec![
                ("n", "new"),
                ("x/space", "status"),
                ("p", "priority"),
                ("v", "kanban"),
                ("[/]", "column"),
                ("?", "help"),
            ],
            View::GitHub => vec![
                ("51-57", "sub-tabs"),
                ("Enter", "open"),
                ("R", "refresh"),
                ("Tab", "cycle"),
                ("?", "help"),
            ],
            View::Notes => vec![("n", "new"), ("e", "edit"), ("d", "del"), ("?", "help")],
            View::Tools => vec![
                ("U", "usage"),
                ("v", "version"),
                ("u", "update"),
                ("x", "run"),
                ("R", "rescan"),
                ("?", "help"),
            ],
            View::Settings => vec![
                ("Tab", "panel"),
                ("/", "search"),
                ("j/k", "move"),
                ("h/l", "change"),
                ("r", "reset"),
                ("?", "help"),
            ],
            View::Debug => vec![("j/k", "section"), ("?", "help")],
        };
        Footer::from_items(&items, &self.theme).render(area, frame.buffer_mut());
    }

    pub(crate) fn render_overlays(&mut self, area: Rect, frame: &mut Frame<'_>) {
        if self.help_open {
            HelpModal::new(&self.theme)
                .sections(meta::help_sections())
                .title("tui — keys")
                .render(area, frame.buffer_mut());
        }
        if self.mode == Mode::ConfirmDelete {
            let msg = if self.batch_delete.is_empty() {
                let name = self
                    .uc
                    .selected_entry()
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
                format!("Move '{name}' to trash?")
            } else {
                format!("Move {} marked item(s) to trash?", self.batch_delete.len())
            };
            ConfirmDialog::new(&self.theme)
                .title("Delete")
                .message(msg)
                .render(area, frame.buffer_mut());
        }
        if self.mode == Mode::Palette {
            self.render_palette(area, frame);
        }
        if self.mode == Mode::Ask {
            self.render_ask(area, frame);
        }
        if self.mode == Mode::ContentSearch {
            self.render_content_search(area, frame);
        }
        if self.mode == Mode::FilePick {
            self.render_file_pick(area, frame);
        }
        if self.mode == Mode::TaskPick {
            self.render_task_pick(area, frame);
        }
        if self.mode == Mode::Usage {
            self.render_usage(area, frame);
        }
        if self.mode == Mode::ToolPeek {
            self.render_tool_peek(area, frame);
        }
        if self.ctrl_held || self.ctrl_held_at.is_some() {
            self.render_chord_hint(area, frame);
        }
        if self.peek_open {
            self.render_peek(area, frame);
        }
        self.toast_manager().render(area, frame.buffer_mut());
    }
}
