//! Preview computations — git detail + syntax-highlighted code text.

use crate::application::ports::Preview;

use super::app::FilesTuiApp;

impl FilesTuiApp {
    pub(crate) fn compute_git_detail(
        &self,
        path: &std::path::Path,
    ) -> Option<(Vec<String>, String, Vec<String>)> {
        let rel = path.strip_prefix(&self.git_dir).ok()?.to_path_buf();
        let rel = rel
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        let hist = self.git.file_history(&self.git_dir, &rel, 3).ok()?;
        let diff = self.git.diff(&self.git_dir, Some(&rel)).unwrap_or_default();
        let add = diff
            .lines()
            .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
            .count();
        let del = diff
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"))
            .count();
        let contrib = self
            .git
            .contributors(&self.git_dir, &rel, 3)
            .unwrap_or_default();
        Some((hist, format!("+{add} -{del}"), contrib))
    }

    /// Per-line blame for the selected file (empty when not in a repo).
    pub(crate) fn compute_blame(&self, path: &std::path::Path) -> Vec<String> {
        let Ok(rel) = path.strip_prefix(&self.git_dir) else {
            return Vec::new();
        };
        let rel = rel
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        self.git.blame(&self.git_dir, &rel).unwrap_or_default()
    }

    pub(crate) fn compute_code_text(&self) -> Option<ratatui::text::Text<'static>> {
        if self.settings.get("preview.syntax", "on") == "off" {
            return None;
        }
        let name = self.preview_target()?.name.clone();
        if let Some(Preview::Text {
            lines,
            is_markdown: false,
            ..
        }) = &self.preview
        {
            if super::highlight::has_syntax(&name) {
                return super::highlight::highlight_code(&name, lines);
            }
        }
        None
    }
}
