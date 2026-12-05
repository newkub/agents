//! The agents app — owns UI state; keys/render/run live in siblings.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use ratatui_ui::Theme;

use crate::adapters::agent::AgentManager;
use crate::adapters::settings::Settings;
use crate::application::agents::AgentsUseCase;
use crate::application::ports::{AgentEvent, ApprovalPrompt};
use crate::application::settings::SettingsUseCase;
use crate::shared::kernel::Result;

use super::theme::github_dark_dimmed;

/// Modal/input mode the app is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Normal — `input` is the chat draft.
    Normal,
    /// `n` new session — `input` holds the name.
    NewSession,
    /// `r` rename session — `input` holds the name.
    RenameSession,
}

/// The cli-agents application.
pub struct AgentsApp {
    /// Agents use case over the `AgentOps` port.
    pub uc: AgentsUseCase<AgentManager>,
    /// Settings use case (`ui.mouse`, `agents.acp`, `agents.model`).
    pub settings: SettingsUseCase<Settings>,
    /// Resolved data dir (sessions/settings under it).
    pub data_dir: PathBuf,
    /// Working dir sessions default to / prompts run in.
    pub work_dir: PathBuf,
    /// Active theme.
    pub theme: Theme,
    /// Chat draft / modal input text.
    pub input: String,
    /// Current modal mode.
    pub mode: Mode,
    /// Pending agent permission prompts (FIFO).
    pub approvals: Vec<ApprovalPrompt>,
    /// In-flight agent stream, if any.
    pub agent_rx: Option<Receiver<AgentEvent>>,
    /// `↑`/`↓` recall position into user-message history.
    pub hist_sel: Option<usize>,
    /// Chat scroll — lines up from the bottom (0 = follow tail).
    pub chat_up: u16,
    /// One-line status message.
    pub message: String,
    /// Set by quit keys.
    pub should_quit: bool,
    /// Mouse capture enabled (`ui.mouse` setting).
    pub mouse: bool,
}

impl AgentsApp {
    /// Build the app for `data_dir` + `work_dir`. `select_last`
    /// (`--continue`) focuses the most recently active session.
    pub fn new(data_dir: PathBuf, work_dir: PathBuf, select_last: bool) -> Result<Self> {
        migrate_legacy(&work_dir, &data_dir);
        let manager = AgentManager::load(&data_dir, &work_dir);
        let settings = SettingsUseCase::new(Settings::load(&data_dir));
        let mouse = settings.get("ui.mouse", "on") == "on";
        let mut uc = AgentsUseCase::new(manager);
        uc.set_acp(settings.get("agents.acp", "on") == "on");
        let model = settings.get("agents.model", "");
        if !model.is_empty() {
            uc.set_model(&model);
        }
        if select_last {
            uc.select_last();
        }
        Ok(Self {
            uc,
            settings,
            data_dir,
            work_dir,
            theme: github_dark_dimmed(),
            input: String::new(),
            mode: Mode::Normal,
            approvals: vec![],
            agent_rx: None,
            hist_sel: None,
            chat_up: 0,
            message: String::new(),
            should_quit: false,
            mouse,
        })
    }

    /// Drain pending stream events into the session log / approval
    /// queue. Called every loop tick.
    pub fn poll_agent(&mut self) {
        let Some(rx) = &self.agent_rx else {
            return;
        };
        let mut done = false;
        loop {
            match rx.try_recv() {
                Ok(ev) => {
                    if let Some(p) = self.uc.apply_event(ev) {
                        self.approvals.push(p);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
            }
        }
        if done {
            self.agent_rx = None;
            if self.uc.busy() {
                self.uc.set_status("agent stream ended");
                // Ensure the busy flag clears even if Done never arrived.
                self.uc.cancel();
            }
        }
        self.chat_up = 0; // keep tail pinned while streaming
    }

    /// Send the chat draft (or run a `/` command).
    pub fn send_input(&mut self) {
        let msg = self.input.trim().to_string();
        self.input.clear();
        self.hist_sel = None;
        if msg.is_empty() {
            return;
        }
        if msg.starts_with('/') {
            self.slash_cmd(&msg);
            return;
        }
        match self.uc.send(&msg) {
            Ok(rx) => {
                self.agent_rx = Some(rx);
                self.chat_up = 0;
            }
            Err(e) => self.status(format!("send failed: {e}")),
        }
    }

    /// Set the status line.
    pub fn status(&mut self, msg: impl Into<String>) {
        self.message = msg.into();
    }
}

/// One-time import of legacy `.tui/` state (from the monolith) into
/// the cli-agents data dir: `agents.json`, `acp_sessions.json`.
fn migrate_legacy(work: &PathBuf, data: &PathBuf) {
    let legacy = work.join(".tui");
    if !legacy.is_dir() {
        return;
    }
    let _ = std::fs::create_dir_all(data);
    for name in ["agents.json", "acp_sessions.json"] {
        let src = legacy.join(name);
        let dst = data.join(name);
        if src.is_file() && !dst.exists() {
            let _ = std::fs::copy(&src, &dst);
        }
    }
}
