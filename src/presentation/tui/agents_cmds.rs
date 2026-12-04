//! Agent chat slash commands + input history recall (`Mode::AgentChat`).

use super::app::FilesTuiApp;

impl FilesTuiApp {
    /// Dispatch a `/`-prefixed chat input. Returns nothing — all feedback
    /// goes through `agents.status`, the session log, or toasts.
    pub(crate) fn agent_slash_cmd(&mut self, input: &str) {
        let body = input.trim_start_matches('/');
        let (cmd, arg) = body
            .split_once(char::is_whitespace)
            .map(|(c, a)| (c, a.trim()))
            .unwrap_or((body, ""));
        match cmd {
            "clear" => {
                self.agents.clear_log();
                self.agents.status = "log cleared".into();
            }
            "new" => {
                self.agents
                    .create(&format!("session-{}", self.agents.len() + 1), self.uc.cwd());
                self.agent_hist_sel = None;
            }
            "rename" => {
                if arg.is_empty() {
                    self.agents.status = "usage: /rename <name>".into();
                } else {
                    self.agents.rename_sel(arg);
                    self.agents.status = format!("renamed → {arg}");
                }
            }
            "export" => self.agents_export(),
            "help" => {
                self.agents.push_reply(
                    "/clear — clear chat log\n\
                     /new — new session\n\
                     /rename <name> — rename session\n\
                     /export — export session to .tui/chats/\n\
                     /model [name] — show/set agent model\n\
                     /tpl <name> — load a [agents.templates] prompt\n\
                     /help — this list"
                        .into(),
                );
            }
            "model" => {
                if arg.is_empty() {
                    let m = self.settings.get("agents.model", "");
                    self.agents.status = if m.is_empty() {
                        format!("cmd: {}", self.agents.cmd_template())
                    } else {
                        format!("model: {m} · cmd: {}", self.agents.cmd_template())
                    };
                } else {
                    self.settings.set("agents.model", arg);
                    self.agents.status = format!("model → {arg}");
                }
            }
            "tpl" | "template" => self.agent_template_cmd(arg),
            "" => self.agents.status = "unknown command: /".into(),
            other => self.agents.status = format!("unknown command: /{other}"),
        }
    }

    /// User messages of the active session, oldest → newest.
    fn agent_hist_msgs(&self) -> Vec<String> {
        self.agents
            .active()
            .map(|s| {
                s.log
                    .iter()
                    .filter(|m| m.role == "user")
                    .map(|m| m.text.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `↑` in AgentChat — recall the previous user message.
    pub(crate) fn agent_hist_prev(&mut self) {
        let msgs = self.agent_hist_msgs();
        if msgs.is_empty() {
            return;
        }
        let next = match self.agent_hist_sel {
            None => msgs.len() - 1,
            Some(0) => return,
            Some(i) => i - 1,
        };
        self.agent_hist_sel = Some(next);
        self.input = msgs[next].clone();
    }

    /// `↓` in AgentChat — step forward; past the newest clears the input.
    pub(crate) fn agent_hist_next(&mut self) {
        let Some(i) = self.agent_hist_sel else {
            return;
        };
        let msgs = self.agent_hist_msgs();
        if i + 1 >= msgs.len() {
            self.agent_hist_sel = None;
            self.input.clear();
        } else {
            self.agent_hist_sel = Some(i + 1);
            self.input = msgs[i + 1].clone();
        }
    }
}

impl FilesTuiApp {
    /// `e` — export the active session log to `<tui>/chats/<name>.md`.
    pub(crate) fn agents_export(&mut self) {
        let Some(sess) = self.agents.active() else {
            self.agents.status = "no session".into();
            return;
        };
        let dir = crate::application::paths::tui_dir(self.uc.cwd()).join("chats");
        let _ = std::fs::create_dir_all(&dir);
        let safe: String = sess
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let path = dir.join(format!("{safe}.md"));
        let mut md = format!(
            "# {}

",
            sess.name
        );
        for m in &sess.log {
            md.push_str(&format!(
                "**{}** · {}

{}

",
                m.role, m.at, m.text
            ));
        }
        match std::fs::write(&path, md) {
            Ok(()) => {
                self.agents.status = format!("exported {}", path.display());
                self.toast("Chat exported", ratatui_ui::toast::ToastLevel::Success);
            }
            Err(e) => self.agents.status = e.to_string(),
        }
    }

    /// `E` — export ALL sessions to `.tui/chats/`.
    pub(crate) fn agents_export_all(&mut self) {
        let dir = crate::application::paths::tui_dir(self.uc.cwd()).join("chats");
        let _ = std::fs::create_dir_all(&dir);
        let mut n = 0;
        for sess in self.agents.sessions() {
            let safe: String = sess
                .name
                .chars()
                .map(|c| {
                    if c.is_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let mut md = format!(
                "# {}

",
                sess.name
            );
            for m in &sess.log {
                md.push_str(&format!(
                    "**{}** · {}

{}

",
                    m.role, m.at, m.text
                ));
            }
            if std::fs::write(dir.join(format!("{safe}.md")), md).is_ok() {
                n += 1;
            }
        }
        self.agents.status = format!("exported {n} sessions");
        self.toast("Chats exported", ratatui_ui::toast::ToastLevel::Success);
    }
    /// `x` — cancel the in-flight agent run (kills the ACP child;
    /// the background thread reports the error and clears `agent_rx`).
    pub(crate) fn agent_cancel(&mut self) {
        if self.agent_rx.is_none() {
            self.agents.status = "nothing running".into();
            return;
        }
        if let Some(pool) = &self.acp {
            if let Ok(mut p) = pool.lock() {
                p.client.kill();
            }
        }
        // Dropping the pool forces a fresh `zeroclaw acp` next send.
        self.acp = None;
        self.agents.status = "cancelled".into();
    }

    /// Answer the front agent permission prompt — digits pick an
    /// option, `Enter`/`y` takes the first, `Esc` cancels.
    pub(crate) fn agent_approval_key(&mut self, key: crossterm::event::KeyEvent) {
        use crossterm::event::KeyCode;
        let Some(p) = self.agent_approvals.first() else {
            return;
        };
        let choice: Option<Option<String>> = match key.code {
            KeyCode::Esc => Some(None),
            KeyCode::Enter => Some(p.options.first().map(|(id, _)| id.clone())),
            KeyCode::Char('y') | KeyCode::Char('a') => {
                Some(p.options.first().map(|(id, _)| id.clone()))
            }
            KeyCode::Char(c) if c.is_ascii_digit() => {
                let idx = if c == '0' {
                    9
                } else {
                    c.to_digit(10).unwrap_or(0) as usize - 1
                };
                p.options.get(idx).map(|(id, _)| Some(id.clone()))
            }
            _ => None,
        };
        if let Some(answer) = choice {
            let p = self.agent_approvals.remove(0);
            let _ = p.respond.send(answer);
            self.agents.status = "approval answered".into();
        }
    }
}
