//! Terminal setup and the main event loop.

use std::io::{self, stdout};
use std::path::PathBuf;
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::shared::kernel::{Error, Result};

use super::app::AgentsApp;

/// Run the agents TUI until the user quits.
/// `data_dir` is the resolved cli-agents data dir; `work_dir` is the
/// process cwd sessions default to; `select_last` resumes the most
/// recently active session (`--continue`).
pub fn run(data_dir: PathBuf, select_last: bool) -> Result<()> {
    let work_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut app = AgentsApp::new(data_dir, work_dir, select_last)?;

    enable_raw_mode().map_err(ui_err)?;
    execute!(stdout(), EnterAlternateScreen).map_err(ui_err)?;
    if app.mouse {
        execute!(stdout(), crossterm::event::EnableMouseCapture).map_err(ui_err)?;
    }

    let backend = CrosstermBackend::new(stdout());
    let mut terminal = Terminal::new(backend).map_err(ui_err)?;

    let outcome = event_loop(&mut terminal, &mut app);

    disable_raw_mode().ok();
    execute!(
        stdout(),
        LeaveAlternateScreen,
        crossterm::event::DisableMouseCapture
    )
    .ok();

    outcome
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut AgentsApp,
) -> Result<()> {
    loop {
        terminal.draw(|frame| app.render(frame)).map_err(ui_err)?;
        app.poll_agent();
        if app.should_quit {
            return Ok(());
        }
        if !event::poll(Duration::from_millis(100)).map_err(ui_err)? {
            continue;
        }
        match event::read().map_err(ui_err)? {
            Event::Key(key)
                if key.kind != KeyEventKind::Release
                    || matches!(key.code, crossterm::event::KeyCode::Modifier(_)) =>
            {
                app.handle_key(key);
            }
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
}

fn ui_err(err: std::io::Error) -> Error {
    Error::Ui(err.to_string())
}
