//! Agents tab — chat input, @-mentions, async send. Split from `agents.rs`.

use super::app::{FilesTuiApp, Mode};

impl FilesTuiApp {
    /// Chat input — `Mode::AgentChat`. `/`-prefixed input runs a slash
    /// command; `↑`/`↓` recall history; `Ctrl+J` inserts a newline.
    pub(crate) fn agents_chat_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        match key.code {
            KeyCode::Esc => self.mode = super::app::Mode::Normal,
            KeyCode::Enter => {
                let msg = self.input.trim().to_string();
                self.input.clear();
                self.agent_hist_sel = None;
                if msg.is_empty() {
                    // noop
                } else if msg.starts_with('/') {
                    self.agent_slash_cmd(&msg);
                } else {
                    self.agent_send_async(&msg);
                }
            }
            KeyCode::Up => self.agent_hist_prev(),
            KeyCode::Down => self.agent_hist_next(),
            KeyCode::Char('j')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.input.push('\n');
                self.agent_hist_sel = None;
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Tab => {
                if let Some(first) = self.agent_suggest.first().cloned() {
                    // replace trailing @token with the path
                    if let Some(at) = self.input.rfind('@') {
                        self.input.truncate(at);
                        self.input.push_str(&first);
                        self.input.push(' ');
                    }
                    self.agent_suggest.clear();
                }
            }
            KeyCode::Char('#') => self.open_task_pick(),
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.input.push(c);
                self.agent_hist_sel = None;
                self.refresh_agent_suggest();
            }
            _ => {}
        }
    }

    /// Recompute @-mention file suggestions from the chat input.
    pub(crate) fn refresh_agent_suggest(&mut self) {
        self.agent_suggest.clear();
        let Some(at) = self.input.rfind('@') else {
            return;
        };
        let token = &self.input[at + 1..];
        if token.contains(' ') {
            return;
        }
        let q = token.to_lowercase();
        let mut hits: Vec<(usize, String)> = vec![];
        if let Ok(rd) = std::fs::read_dir(self.uc.cwd()) {
            for e in rd.flatten().take(400) {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if name.contains(&q) {
                    hits.push((name.len(), e.file_name().to_string_lossy().into_owned()));
                }
            }
        }
        hits.sort();
        hits.truncate(8);
        self.agent_suggest = hits.into_iter().map(|(_, n)| format!("@{n}")).collect();
    }

    /// Send a chat message on a background thread — UI stays responsive.
    pub(crate) fn agent_send_async(&mut self, msg: &str) {
        let Some(sess) = self.agents.active() else {
            self.agents.status = "no session".into();
            return;
        };
        let name = sess.name.clone();
        let dir = sess.dir.clone();
        // record the user message immediately (sync, cheap)
        if let Err(e) = self.agents.send_user(msg) {
            self.agents.status = e.to_string();
            return;
        }
        let msg = msg.to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        use crate::adapters::agent_run::AgentEvent;
        // Prefer the ZeroClaw ACP protocol (persistent sessions,
        // streamed deltas); fall back to the one-shot cmd template.
        if self.settings.get("agents.acp", "on") == "on" && !self.acp_dead {
            if self.acp.is_none() {
                match crate::adapters::agent_run::acp_connect(
                    &crate::application::paths::tui_dir(self.uc.cwd()).join("acp_sessions.json"),
                ) {
                    Ok(pool) => {
                        self.acp = Some(std::sync::Arc::new(std::sync::Mutex::new(pool)));
                    }
                    Err(e) => {
                        self.acp_dead = true;
                        self.agents.status = format!("acp unavailable ({e}) — one-shot fallback");
                    }
                }
            }
            if let Some(pool) = self.acp.clone() {
                let name = name.clone();
                let dir = dir.clone();
                std::thread::spawn(move || {
                    let reply = match crate::adapters::agent_run::acp_prompt_stream(
                        &pool, &name, &msg, &dir, &tx,
                    ) {
                        Ok(out) => out.trim().to_string(),
                        Err(e) => format!("⚠ {e}"),
                    };
                    let _ = tx.send(AgentEvent::Done(reply));
                });
                self.agent_rx = Some(rx);
                self.agents.status = "sending… (acp)".into();
                return;
            }
        }
        let mut cmd = self.agents.cmd_template();
        let model = self.settings.get("agents.model", "");
        if !model.is_empty() {
            cmd = cmd.replace("{model}", &model);
        }
        std::thread::spawn(move || {
            let reply = match crate::adapters::agent_cmd::run_agent(&cmd, &name, &msg, &dir) {
                Ok(out) => out.trim().to_string(),
                Err(e) => format!("⚠ {e}"),
            };
            let _ = tx.send(AgentEvent::Done(reply));
        });
        self.agent_rx = Some(rx);
        self.agents.status = "sending…".into();
    }

    /// Enter on a file in the Agents left sidebar — drop `@<path>` into the
    /// chat draft so the next message references it.
    pub(crate) fn file_to_chat(&mut self) {
        let Some(e) = self.uc.selected_entry() else {
            return;
        };
        let rel = e
            .path
            .strip_prefix(self.uc.cwd())
            .unwrap_or(&e.path)
            .to_string_lossy()
            .replace('\\', "/");
        self.input = format!("@{rel} ");
        self.mode = Mode::AgentChat;
        self.agent_hist_sel = None;
        self.agent_suggest.clear();
    }
}
