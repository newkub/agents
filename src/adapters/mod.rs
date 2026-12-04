//! Adapters — concrete implementations of the application ports.

pub mod acp;
mod acp_calls;
pub mod acp_proto;
#[cfg(test)]
mod acp_proto_tests;
pub mod agent;
mod agent_chat;
pub mod agent_cmd;
pub mod agent_run;
mod agent_store;
#[cfg(test)]
mod agent_tests;
pub mod filesystem;
pub mod formatter;
pub mod git;
pub mod github;
pub mod github_rows;
pub mod lsp;
pub mod lsp_proto;
pub mod lsp_spawn;
pub mod notes;
pub mod preview;
pub mod settings;
pub mod sqlite;
pub mod system;
pub mod tasks;
mod tasks_ops;
mod tasks_store;
pub mod tools;
pub mod tools_sources;
mod tools_sources_sys;
pub mod watcher;
