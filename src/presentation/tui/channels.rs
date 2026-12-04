//! Background channel drains — tools scan, github rows, ask replies.

use super::app::FilesTuiApp;

impl FilesTuiApp {
    /// Poll all background receivers once per tick.
    pub(crate) fn drain_channels(&mut self) {
        if let Some(rx) = &self.tools_rx {
            if let Ok(list) = rx.try_recv() {
                self.tools.replace(list);
                self.tools_rx = None;
            }
        }
        if let Some(rx) = &self.gh_rx {
            if let Ok((gh, rows)) = rx.try_recv() {
                self.gh.replace(gh);
                self.gh_rows = rows;
                self.gh_rx = None;
            }
        }
        if let Some(rx) = &self.help_rx {
            if let Ok((name, text)) = rx.try_recv() {
                self.help_cache.insert(name, text);
                self.help_rx = None;
            }
        }
        if let Some(rx) = self.agent_rx.take() {
            use crate::adapters::agent_run::AgentEvent;
            let mut finished = false;
            loop {
                match rx.try_recv() {
                    Ok(AgentEvent::Delta(d)) => self.agents.push_delta(&d),
                    Ok(AgentEvent::Approval(p)) => {
                        if self.agent_approvals.len() < 4 {
                            self.agent_approvals.push(p);
                        } else {
                            // Queue full — cancel so the agent never hangs.
                            let _ = p.respond.send(None);
                        }
                    }
                    Ok(AgentEvent::Tool(t)) => self.agents.push_tool(&t),
                    Ok(AgentEvent::Done(reply)) => {
                        self.agents.push_reply(reply);
                        self.agents.status = "replied".into();
                        finished = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.agents.status = "agent disconnected".into();
                        finished = true;
                        break;
                    }
                }
            }
            if !finished {
                self.agent_rx = Some(rx);
            }
        }
        if let Some(rx) = &self.git_job_rx {
            if let Ok((label, res)) = rx.try_recv() {
                match res {
                    Ok(()) => {
                        self.toast(
                            format!("{label} done"),
                            ratatui_ui::toast::ToastLevel::Success,
                        );
                        self.refresh_git();
                    }
                    Err(e) => {
                        self.toast(
                            format!("{label}: {e}"),
                            ratatui_ui::toast::ToastLevel::Error,
                        );
                    }
                }
                self.git_job_rx = None;
            }
        }
        if let Some(rx) = &self.ask_rx {
            if let Ok(out) = rx.try_recv() {
                self.ask_input.push_str(&out);
                self.ask_busy = false;
                self.ask_rx = None;
            }
        }
    }
}

impl FilesTuiApp {
    /// Fetch `<cmd> --help` for a tool on a background thread (cached).
    pub(crate) fn spawn_help(&mut self, name: &str, cmd: &str) {
        self.spawn_cmd_cache(name, &format!("{cmd} --help"), "help failed");
    }

    /// Run `<cmd>` bare (no args) on a background thread — output lands in
    /// the help cache under `run:<name>` so the Usage pane shows it.
    pub(crate) fn spawn_run(&mut self, name: &str, cmd: &str) {
        self.spawn_cmd_cache(&format!("run:{name}"), cmd, "run failed");
    }

    /// Run `full` on a background thread; stdout (≤8 KiB) lands in the help
    /// cache under `key`. Skipped when `key` is cached or a fetch is in flight.
    fn spawn_cmd_cache(&mut self, key: &str, full: &str, err: &str) {
        if self.help_cache.contains_key(key) || self.help_rx.is_some() {
            return;
        }
        let key = key.to_string();
        let full = full.to_string();
        let err = err.to_string();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            #[cfg(windows)]
            let out = std::process::Command::new("cmd")
                .args(["/C", &full])
                .output();
            #[cfg(not(windows))]
            let out = std::process::Command::new("sh")
                .args(["-c", &full])
                .output();
            let text = out
                .map(|o| {
                    let s = String::from_utf8_lossy(&o.stdout).to_string();
                    s.chars().take(8192).collect()
                })
                .unwrap_or_else(|e| format!("{err}: {e}"));
            let _ = tx.send((key, text));
        });
        self.help_rx = Some(rx);
    }
}
