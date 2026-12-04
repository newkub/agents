//! Debug tab — internal state inspector (visible when debug.enabled=on).
//! Sidebar sections | detail pane.

use ratatui::text::{Line, Span};

use super::app::FilesTuiApp;

const SECTIONS: &[&str] = &[
    "Overview",
    "Data Store",
    "Git",
    "LSP",
    "Agents",
    "Tools",
    "Watcher",
];

impl FilesTuiApp {
    pub(crate) fn debug_lines(&self) -> Vec<Line<'static>> {
        let mut v = vec![];
        let mut row = |k: &str, val: String| {
            v.push(Line::from(vec![
                Span::styled(format!("{k:<16}"), self.theme.muted_style()),
                Span::styled(val, self.theme.fg_style()),
            ]));
        };
        match SECTIONS[self.debug_sel.min(SECTIONS.len() - 1)] {
            "Overview" => {
                row("cwd", self.uc.cwd().display().to_string());
                row("view", format!("{:?}", self.view));
                row("entries", self.uc.entries().len().to_string());
                row("hidden", self.uc.show_hidden.to_string());
                row(
                    "watcher",
                    if self.watcher.is_some() { "on" } else { "off" }.into(),
                );
            }
            "Data Store" => {
                let dir = crate::application::paths::tui_dir(self.uc.cwd());
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for e in rd.flatten() {
                        let n = e.file_name().to_string_lossy().into_owned();
                        let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
                        row(&n, crate::domain::operations::format_size(sz));
                    }
                } else {
                    row(".tui/", "(none)".into());
                }
            }
            "Git" => {
                row("root", self.git_dir.display().to_string());
                if let Ok(r) = self.git.status(&self.git_dir) {
                    row("report", format!("{r:?}").chars().take(200).collect());
                } else {
                    row("report", "(not a repo)".into());
                }
            }
            "LSP" => {
                let p = self.uc.selected_entry().map(|e| e.path.clone());
                let n = p
                    .as_ref()
                    .map(|x| self.lsp.diagnostics(x).len())
                    .unwrap_or(0);
                row("diags(selected)", n.to_string());
                row("servers", "see .tui.toml [lsp]".into());
            }
            "Agents" => {
                row("sessions", self.agents.len().to_string());
                for s in self.agents.sessions().iter().take(10) {
                    row("-", s.name.clone());
                }
            }
            "Tools" => {
                let rows = self.tools.list();
                row("count", rows.len().to_string());
                row("status", self.tools.status().to_string());
            }
            _ => {
                row("root", self.watch_root.display().to_string());
                row("dirty", "(polls 1.5s)".into());
            }
        }
        v
    }
}
