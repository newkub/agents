---
name: agents-cli
description: Wrikka agents — headless-first coding-agent CLI + TUI (ratatui over ZeroClaw ACP, clean architecture, SQLite sessions)
related:
  - follow-agents-md
  - follow-monorepo
---

# AGENTS.md — apps/agents

## Goal

Standalone Rust coding-agent CLI + TUI — ratatui interface over
ZeroClaw (ACP or one-shot runner), clean architecture
(`domain → application → adapters → presentation`), session persistence
in SQLite. See `README.md` for the full surface.

## Scope

- Standalone crate: own `Cargo.toml` + `Cargo.lock` — NOT a bun/moon
  workspace and NOT part of the root cargo workspace (root
  `Cargo.toml` has `members = []`). Build/test with `cargo` in this
  directory.
- Entry points: `src/lib.rs` (library) + `src/main.rs` (CLI/TUI bin).

## Rules

- Keep the clean-architecture layering; `domain/` stays pure.
- Known gap (deps audit, `.agents/reports/deps-audit.md`):
  `ratatui-ui = { path = "../packages/packages/rs-lib-ratatui-ui" }`
  resolves to a path that does not exist — the crate cannot build
  until the rs-lib sources land or the dep is removed.

## Expected Outcome

- `cargo test` green once the broken path dep above is resolved.
