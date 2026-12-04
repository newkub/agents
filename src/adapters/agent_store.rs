//! Agent session persistence helpers — serialize sessions into sqlite
//! `AgentRow`s (whole session as a JSON blob). Split out of `agent.rs`
//! to stay under the 250-line file budget.

use super::agent::AgentSession;
use super::sqlite::AgentRow;

/// Serialize sessions into sqlite rows.
pub(crate) fn agent_rows(sessions: &[AgentSession]) -> Vec<AgentRow> {
    sessions
        .iter()
        .enumerate()
        .filter_map(|(ord, s)| {
            serde_json::to_string(s).ok().map(|data| AgentRow {
                name: s.name.clone(),
                data,
                ord,
            })
        })
        .collect()
}
