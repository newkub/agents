//! Adapters — concrete implementations of the application ports.

pub mod acp;
mod acp_calls;
pub mod acp_proto;
#[cfg(test)]
mod acp_proto_tests;
pub mod agent;
mod agent_chat;
pub mod agent_cmd;
mod agent_run;
mod agent_store;
mod agent_stream;
#[cfg(test)]
mod agent_tests;
pub mod settings;
pub mod sqlite;
