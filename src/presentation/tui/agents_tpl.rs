//! `/tpl` prompt-template command — loads `[agents.templates]` entries
//! from `.tui.toml` into the chat input (split from `agents.rs`).

use super::app::FilesTuiApp;

impl FilesTuiApp {
    /// `/tpl <name> [args]` — load an `[agents.templates]` prompt into
    /// the chat input with `{input}`/`{cwd}`/`{alias}` expanded.
    pub(crate) fn agent_template_cmd(&mut self, arg: &str) {
        let mut parts = arg.splitn(2, char::is_whitespace);
        let name = parts.next().unwrap_or("");
        let extra = parts.next().unwrap_or("").trim();
        if name.is_empty() {
            let tpls = crate::adapters::agent_cmd::agent_templates(self.uc.cwd());
            if tpls.is_empty() {
                self.agents.status = "no [agents.templates] in .tui.toml".into();
            } else {
                self.agents.status = format!(
                    "templates: {}",
                    tpls.iter()
                        .map(|(n, _)| n.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            return;
        }
        let tpls = crate::adapters::agent_cmd::agent_templates(self.uc.cwd());
        let Some((_, tpl)) = tpls.iter().find(|(n, _)| n == name) else {
            self.agents.status = format!("unknown template: {name}");
            return;
        };
        let alias = self
            .agents
            .active()
            .map(|s| s.name.clone())
            .unwrap_or_default();
        self.input = tpl
            .replace("{input}", extra)
            .replace("{cwd}", &self.uc.cwd().display().to_string())
            .replace("{alias}", &alias);
        self.agents.status = format!("template {name} loaded — Enter to send");
    }
}
