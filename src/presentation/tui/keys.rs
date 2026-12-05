//! Key handling for the agents TUI.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::adapters::agent_cmd;

use super::app::{AgentsApp, Mode};

impl AgentsApp {
    /// Top-level key dispatch — approvals first, then modal modes,
    /// then normal chat input.
    pub fn handle_key(&mut self, key: KeyEvent) {
        if !self.approvals.is_empty() {
            self.approval_key(key);
            return;
        }
        match self.mode {
            Mode::NewSession => self.name_key(key, true),
            Mode::RenameSession => self.name_key(key, false),
            Mode::Normal => self.normal_key(key),
        }
    }

    /// Normal mode — the input box is always the chat draft.
    fn normal_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Enter => self.send_input(),
            KeyCode::Esc => {
                if self.input.is_empty() {
                    self.should_quit = true;
                } else {
                    self.input.clear();
                    self.hist_sel = None;
                }
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true;
            }
            KeyCode::Tab => self.uc.move_sel(1),
            KeyCode::BackTab => self.uc.move_sel(-1),
            KeyCode::Up => self.hist_prev(),
            KeyCode::Down => self.hist_next(),
            KeyCode::PageUp => self.chat_up = self.chat_up.saturating_add(10),
            KeyCode::PageDown => self.chat_up = self.chat_up.saturating_sub(10),
            KeyCode::Home => self.chat_up = u16::MAX,
            KeyCode::End => self.chat_up = 0,
            KeyCode::Char('n') if self.input.is_empty() => {
                self.mode = Mode::NewSession;
                self.input.clear();
            }
            KeyCode::Char('r') if self.input.is_empty() => {
                self.mode = Mode::RenameSession;
                self.input.clear();
            }
            KeyCode::Char('x') if self.input.is_empty() => {
                if self.agent_rx.is_some() {
                    self.uc.cancel();
                    self.agent_rx = None;
                } else {
                    self.status("nothing running");
                }
            }
            KeyCode::Char('e') if self.input.is_empty() => self.export_active(),
            KeyCode::Backspace => {
                self.input.pop();
                self.hist_sel = None;
            }
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                self.input.push(c);
                self.hist_sel = None;
            }
            _ => {}
        }
    }

    /// `NewSession`/`RenameSession` name input.
    fn name_key(&mut self, key: KeyEvent, create: bool) {
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Enter => {
                let name = self.input.trim().to_string();
                self.input.clear();
                self.mode = Mode::Normal;
                if !name.is_empty() {
                    if create {
                        let dir = self.work_dir.clone();
                        match self.uc.create_session(&name, &dir) {
                            Ok(_) => self.status(format!("session '{name}' created")),
                            Err(e) => self.status(format!("create failed: {e}")),
                        }
                    } else {
                        match self.uc.rename_active(&name) {
                            Ok(()) => self.status(format!("renamed → {name}")),
                            Err(e) => self.status(format!("rename failed: {e}")),
                        }
                    }
                }
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.input.push(c);
            }
            _ => {}
        }
    }

    /// `↑` — recall the previous user message into the draft.
    fn hist_prev(&mut self) {
        let msgs = self.hist_msgs();
        if msgs.is_empty() {
            return;
        }
        let next = match self.hist_sel {
            None => msgs.len() - 1,
            Some(0) => return,
            Some(i) => i - 1,
        };
        self.hist_sel = Some(next);
        self.input = msgs[next].clone();
    }

    /// `↓` — step forward; past the newest clears the draft.
    fn hist_next(&mut self) {
        let Some(i) = self.hist_sel else {
            return;
        };
        let msgs = self.hist_msgs();
        if i + 1 >= msgs.len() {
            self.hist_sel = None;
            self.input.clear();
        } else {
            self.hist_sel = Some(i + 1);
            self.input = msgs[i + 1].clone();
        }
    }

    /// User messages of the active session, oldest → newest.
    fn hist_msgs(&self) -> Vec<String> {
        self.uc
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

    /// Answer the front approval prompt — digits pick an option,
    /// `Enter`/`y` takes the first, `Esc` cancels.
    fn approval_key(&mut self, key: KeyEvent) {
        let Some(p) = self.approvals.first() else {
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
            let p = self.approvals.remove(0);
            let _ = p.respond.send(answer);
            self.status("approval answered");
        }
    }

    /// `/`-prefixed chat commands.
    pub fn slash_cmd(&mut self, input: &str) {
        let body = input.trim_start_matches('/');
        let (cmd, arg) = body
            .split_once(char::is_whitespace)
            .map(|(c, a)| (c, a.trim()))
            .unwrap_or((body, ""));
        match cmd {
            "clear" => {
                self.uc.clear_log();
                self.status("log cleared");
            }
            "new" => {
                let name = if arg.is_empty() {
                    format!("session-{}", self.uc.len() + 1)
                } else {
                    arg.to_string()
                };
                let dir = self.work_dir.clone();
                match self.uc.create_session(&name, &dir) {
                    Ok(_) => self.status(format!("session '{name}' created")),
                    Err(e) => self.status(format!("create failed: {e}")),
                }
            }
            "rename" => {
                if arg.is_empty() {
                    self.status("usage: /rename <name>");
                } else {
                    match self.uc.rename_active(arg) {
                        Ok(()) => self.status(format!("renamed → {arg}")),
                        Err(e) => self.status(format!("rename failed: {e}")),
                    }
                }
            }
            "delete" => {
                self.uc.delete_active();
                self.status("session deleted");
            }
            "export" => self.export_active(),
            "sessions" | "list" => self.list_sessions_to_chat(),
            "model" => {
                if arg.is_empty() {
                    self.status(format!(
                        "model: {} · cmd: {}",
                        self.settings.get("agents.model", "(default)"),
                        self.uc.cmd_template()
                    ));
                } else {
                    self.settings.set("agents.model", arg);
                    self.uc.set_model(arg);
                    self.status(format!("model → {arg}"));
                }
            }
            "acp" => {
                let on = arg != "off";
                self.settings.set("agents.acp", if on { "on" } else { "off" });
                self.uc.set_acp(on);
                self.status(format!("acp {}", if on { "on" } else { "off" }));
            }
            "tpl" | "template" => self.template_cmd(arg),
            "quit" => self.should_quit = true,
            "help" => self.help_to_chat(),
            "" => self.status("unknown command: /"),
            other => self.status(format!("unknown command: /{other}")),
        }
    }

    /// `/tpl <name> [args]` — load an `[agents.templates]` prompt
    /// into the chat draft with `{input}`/`{cwd}`/`{alias}` expanded.
    fn template_cmd(&mut self, arg: &str) {
        let mut parts = arg.splitn(2, char::is_whitespace);
        let name = parts.next().unwrap_or("");
        let extra = parts.next().unwrap_or("").trim();
        let tpls = self.uc.templates(&self.work_dir);
        if name.is_empty() {
            self.status(if tpls.is_empty() {
                "no [agents.templates] in cli-agents.toml".to_string()
            } else {
                format!(
                    "templates: {}",
                    tpls.iter()
                        .map(|(n, _)| n.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            });
            return;
        }
        let Some((_, tpl)) = tpls.iter().find(|(n, _)| n == name) else {
            self.status(format!("unknown template: {name}"));
            return;
        };
        let alias = self
            .uc
            .active()
            .map(|s| s.name.clone())
            .unwrap_or_default();
        self.input = agent_cmd::expand_template(tpl, extra, &self.work_dir, &alias);
        self.status(format!("template {name} loaded — Enter to send"));
    }

    /// Export the active session to `<data>/chats/<name>.md`.
    pub fn export_active(&mut self) {
        match self.uc.export_active(&self.data_dir) {
            Ok(path) => {
                self.status(format!("exported {}", path.display()));
                self.uc.push_note(&format!("exported session → {}", path.display()));
            }
            Err(e) => self.status(format!("export failed: {e}")),
        }
    }

    /// `/help` — command list into the chat as a note line.
    fn help_to_chat(&mut self) {
        self.uc.push_note(
            "/clear — clear chat log\n\
             /new [name] — new session\n\
             /rename <name> — rename session\n\
             /delete — delete session\n\
             /export — export session to <data>/chats/\n\
             /sessions — list sessions\n\
             /model [name] — show/set agent model\n\
             /acp [on|off] — ZeroClaw ACP protocol\n\
             /tpl <name> — load a [agents.templates] prompt\n\
             /quit — exit\n\
             /help — this list",
        );
    }

    /// `/sessions` — session list into the chat as a note line.
    fn list_sessions_to_chat(&mut self) {
        let rows: Vec<String> = self
            .uc
            .sessions()
            .iter()
            .enumerate()
            .map(|(i, s)| {
                format!(
                    "{} {} — {} msg(s), dir {}",
                    if i == self.uc.sel() { "*" } else { " " },
                    s.name,
                    s.log.len(),
                    s.dir.display()
                )
            })
            .collect();
        self.uc.push_note(&rows.join("\n"));
    }
}
