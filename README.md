# cli-agents

A headless-first coding-agent CLI + TUI — ratatui interface over ZeroClaw (ACP or one-shot runner), clean architecture, session persistence in SQLite.

[API References](#api-references) · [Development](#development) · [License](#license)

## Introduction

Run coding agents from the shell — prompt in, streamed reply out — with or without the TUI.

`cli-agents` drives ZeroClaw (`zeroclaw acp` streaming protocol when available, else a configurable `zeroclaw agent` one-shot command) through adapter ports. Bare `cli-agents` opens the ratatui TUI; `cli-agents "<prompt>"` runs headless with the reply streamed to stdout; sessions persist in `<data-dir>/agents.db`.

## Features

The capability set of the crate.

| Feature | Description | Concept | Principle |
|---|---|---|---|
| Headless Runs | `cli-agents "<prompt>"` streams the agent reply to stdout | `AgentEvent` stream (Delta/Tool/Done) | Agents compose in scripts |
| Interactive TUI | Bare/`tui`/`-c` → ratatui session UI | `presentation::tui` | Same sessions, visual mode |
| Session Store | Sessions/messages in `agents.db` (sqlite); legacy `agents.json` fallback | `agent_store` adapter | Resume and audit |
| Session Ops | `new`/`delete`/`sessions`/`session list`/`export`/`import`/`attach`/`stats` | session management cmds | Portable chat logs |
| ACP Protocol | ZeroClaw ACP streaming (`zeroclaw acp`) with persisted session ids | `adapters::acp` + `acp_sessions.json` | Stateful agent sessions |
| Permission Gate | Headless approvals auto-deny unless the command matches `[agents] allow` in `cli-agents.toml` | exact strings or prefix globs (`"cargo *"`) | Safe headless autonomy |
| Clean Architecture | `domain → application → adapters → presentation` | agent/acp/settings ports | Backend swappable |

## How it Works

`cli::dispatch` routes argv: interactive outcomes launch the TUI; prompt strings and subcommands run through `AgentsUseCase` → agent/ACP adapters → ZeroClaw; sessions persist to sqlite under the data dir.

```text
argv ──► cli::dispatch ──► Outcome::Interactive → presentation::tui (ratatui)
                     ├──► "<prompt>"          → headless run → stdout stream
                     └──► subcommand           → session/stats cmds
                                                        │ ports
                        ┌───────────────────────────────┼────────────────────┐
                        ▼                               ▼                    ▼
              adapters::agent/acp               adapters::sqlite      adapters::settings
              (zeroclaw acp | agent cmd)        (agents.db)           (cli-agents.toml)
data dir: agents.db · acp_sessions.json · chats/ · exports/   (CLI_AGENTS_HOME, default ~/cli-agents)
```

## Get Started

Prerequisites — Rust 1.70+ (`rustup`), ZeroClaw (`zeroclaw`) on PATH; verify with `cargo --version` and `zeroclaw --version`.

```bash
git clone https://github.com/wrikka/cli-agents && cd cli-agents
cargo build --release
./target/release/cli-agents "summarize this repo"
./target/release/cli-agents sessions
```

Expected: the agent reply streams to stdout; `sessions` lists stored sessions.

## Usage

Subcommands for scripting; prompt strings and bare invocation for agent runs and the TUI.

### TUI

```bash
cli-agents                  # interactive agent TUI
cli-agents tui              # explicit
cli-agents -c               # resume most recent session
```

### Headless prompt

```bash
cli-agents "refactor src/main.rs" --cwd /path/to/repo
cli-agents "run the tests" --model <name> --session work
cli-agents -- "prompt starting with a dash"
```

### CLI

```bash
cli-agents sessions | session list
cli-agents new <name>
cli-agents delete <name>
cli-agents export <name>                  # session log → <data>/chats/ (markdown)
cli-agents session export <name> [--out f]   # session as JSON
cli-agents session import <file>
cli-agents attach <name> [--follow] [-f]  # tail session messages
cli-agents stats [--session <name>] [--json]
```

## Configuration

`cli-agents.toml` and global flags.

| Variable / file | Required | Purpose |
|---|---|---|
| `cli-agents.toml` | no | `[agents] cmd` template (default `zeroclaw agent -a {{alias}} -m {{msg}}`), `[agents] model`, `[agents] allow` permission globs, `[agents.templates]` prompt templates |
| `--data-dir <dir>` / `CLI_AGENTS_HOME` | no | Data directory (default `~/cli-agents`) |
| `-c` / `--continue` | no | Resume most recent session |
| `--session <name>` | no | Use a named session |
| `--cwd <dir>` | no | Run the agent in `<dir>` |
| `--model <name>` | no | Override `agents.model` for this run |
| `--no-acp` | no | Disable ZeroClaw ACP (one-shot runner) |
| `--tpl <name>` | no | Apply an `[agents.templates]` prompt |
| `--out` / `--follow` / `--json` / `--` | no | Export file / attach tail / JSON output / prompt separator |

Headless approvals: permission prompts auto-deny unless the command matches `[agents] allow` — exact strings or prefix globs (`"cargo *"` allows any cargo command, `"*"` allows everything).

## For Agents

Agent-facing contract for contributors.

- `src/application/ports.rs` — port traits adapters implement
- `src/cli.rs` `print_usage` — canonical command surface
- `cli-agents.toml` `[agents] allow` — headless permission gate
- Backend: ZeroClaw ACP (`zeroclaw acp`) when available, else `cli-agents.toml` `[agents] cmd`

## API References

Subcommands and flags.

### `cli-agents <command>`

| API | Option | Description |
|---|---|---|
| `cli-agents <command>` | `--` | `tui`, `sessions`/`session list`, `new`, `delete`, `export`, `session export`, `session import`, `attach`, `stats`, `help`; or a `"<prompt>"` for headless run |
| | `--data-dir <dir>` | Data dir (env `CLI_AGENTS_HOME`, default `~/cli-agents`) |
| | `--json` | Machine-readable output (list commands) |
| | `-c` / `--continue` | Resume most recent session |
| | `--session <name>` | Use a named session |
| | `--cwd <dir>` | Run agent in `<dir>` |
| | `--model <name>` | Override `agents.model` |
| | `--no-acp` | Disable ZeroClaw ACP path |
| | `--tpl <name>` | Apply an `[agents.templates]` prompt |
| | `session export <name> [--out f]` | Export session as JSON |
| | `session import <file>` | Import session(s) from JSON |
| | `attach <name> [--follow] [-f]` | Tail session messages from `agents.db` |
| | `stats [--session <name>]` | Message/char counts per session |

## Resources

Documentation and project files.

- `Cargo.toml` — crate metadata and dependencies
- `src/cli.rs` — dispatch and canonical usage text
- `src/application/paths.rs` — data-dir resolution (`--data-dir` > `CLI_AGENTS_HOME` > `~/cli-agents`)

## Development

```bash
git clone https://github.com/wrikka/cli-agents && cd cli-agents
cargo check
cargo test
cargo clippy --all-targets
cargo run            # TUI
cargo run -- "hello" # headless prompt
```

| Task | Command |
|---|---|
| Check | `cargo check` |
| Tests | `cargo test` |
| Lint | `cargo clippy --all-targets` |
| Run TUI | `cargo run` |
| Run headless | `cargo run -- "<prompt>"` |

## License

MIT — declared in `Cargo.toml` (`license = "MIT"`).
