//! `cli-agents` — dual-mode entry point.
//!
//! - `cli-agents` (no args), `cli-agents tui`, or `-c`/`--continue` →
//!   interactive ratatui TUI.
//! - `cli-agents "<prompt>"` → headless run; reply streams to stdout.
//! - `cli-agents <subcommand>` → non-interactive text/`--json` output.
//!
//! Global flags: `--data-dir <path>` (or `CLI_AGENTS_HOME` env,
//! default `~/cli-agents`), `--json`, `-c`/`--continue`,
//! `--session <name>`.

mod cli;

use std::process::ExitCode;

use cli_agents::presentation::tui;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::dispatch(args) {
        Ok(cli::Outcome::Interactive {
            data_dir,
            select_last,
        }) => match tui::run(data_dir, select_last) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("cli-agents: {e}");
                ExitCode::FAILURE
            }
        },
        Ok(cli::Outcome::Done) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("cli-agents: {e}");
            ExitCode::from(2)
        }
    }
}
