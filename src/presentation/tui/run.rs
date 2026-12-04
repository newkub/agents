//! Terminal setup and the main event loop.

use std::io::{self, stdout};
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::shared::kernel::{Error, Result};

use super::app::FilesTuiApp;

/// Run the file manager until the user quits.
pub fn run() -> Result<()> {
    let mut app = FilesTuiApp::new(None)?;
    app.sync_tree();

    enable_raw_mode().map_err(ui_err)?;
    execute!(stdout(), EnterAlternateScreen).map_err(ui_err)?;
    if app.settings.get("ui.mouse", "on") == "on" {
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
    app: &mut FilesTuiApp,
) -> Result<()> {
    loop {
        terminal.draw(|frame| app.render(frame)).map_err(ui_err)?;
        app.tick();
        if app.should_quit {
            return Ok(());
        }
        if !event::poll(Duration::from_millis(100)).map_err(ui_err)? {
            continue;
        }
        match event::read().map_err(ui_err)? {
            // Modifier releases must pass through so the Ctrl chord hint
            // knows when Ctrl is let go.
            Event::Key(key)
                if key.kind != KeyEventKind::Release
                    || matches!(key.code, crossterm::event::KeyCode::Modifier(_)) =>
            {
                app.handle_key(key);
            }
            Event::Mouse(mouse) => app.handle_mouse(mouse),
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
}

fn ui_err(err: std::io::Error) -> Error {
    Error::Ui(err.to_string())
}
