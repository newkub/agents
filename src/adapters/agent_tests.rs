//! Agent manager tests — lifecycle + cmd-template send.

use super::agent::*;

#[test]
fn session_lifecycle() {
    let dir = std::env::temp_dir().join(format!("cli-agents-agent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut m = AgentManager::load(&dir, &dir);
    assert_eq!(m.len(), 1); // default session
    m.create("work", &dir);
    assert_eq!(m.len(), 2);
    m.rename_sel("renamed");
    assert_eq!(m.sessions()[1].name, "renamed");
    m.delete_sel();
    assert_eq!(m.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn send_uses_cmd_template() {
    let dir = std::env::temp_dir().join(format!("cli-agents-agent2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut m = AgentManager::load(&dir, &dir);
    // `git --version` ignores {msg} but exercises spawn+capture for real
    m.set_acp_enabled(false);
    m.set_cmd("git --version");
    m.send("hello").unwrap();
    let log = &m.sessions()[0].log;
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].role, "user");
    assert!(log[1].text.contains("git version"));
    let _ = std::fs::remove_dir_all(&dir);
}
