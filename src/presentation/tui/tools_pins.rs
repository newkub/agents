//! Tool pin/favorites — settings-backed (`tools.pinned`). Split from
//! `tools.rs` for the 250-line rule.

use super::app::FilesTuiApp;

impl FilesTuiApp {
    /// Pinned tool names from settings (`tools.pinned` JSON array).
    pub(crate) fn tool_pinned_set(&self) -> Vec<String> {
        serde_json::from_str::<Vec<String>>(&self.settings.get("tools.pinned", "[]"))
            .unwrap_or_default()
    }

    /// Is `name` pinned?
    pub(crate) fn tool_pinned(&self, name: &str) -> bool {
        self.tool_pinned_set().iter().any(|n| n == name)
    }

    /// `p` — pin/unpin the selected tool.
    pub(crate) fn tool_pin_toggle(&mut self) {
        let list = self.tools.list();
        let Some(name) = list.get(self.tool_sel).map(|t| t.0.clone()) else {
            return;
        };
        let mut pins = self.tool_pinned_set();
        if let Some(i) = pins.iter().position(|n| *n == name) {
            pins.remove(i);
        } else {
            pins.push(name);
        }
        self.settings.set(
            "tools.pinned",
            &serde_json::to_string(&pins).unwrap_or_default(),
        );
    }
}
