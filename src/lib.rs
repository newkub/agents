//! # `agents`
//!
//! Standalone headless-first coding-agent CLI with an optional
//! interactive ratatui TUI. `agents "<prompt>"` runs an agent
//! headless and streams the reply to stdout; `agents` (no args)
//! opens the chat TUI (sessions, approvals, slash commands).
//! Follows Clean Architecture: `domain` (pure models) → `application`
//! (use cases + ports) → `adapters` (agent/ACP/sqlite stores) →
//! `presentation` (TUI) / `cli` (binary arg parsing).
//!
//! [`ratatui`]: https://docs.rs/ratatui

pub mod adapters;
pub mod application;
pub mod domain;
pub mod mcp;
pub mod presentation;
pub mod shared;
