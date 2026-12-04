//! ACP protocol unit tests (split from `acp_proto.rs`).

use super::acp_proto::*;
use serde_json::json;

#[test]
fn request_roundtrip() {
    let line = request(1, "session/new", json!({"agentAlias":"main"}));
    let msg = parse_line(&line).expect("parse");
    assert_eq!(msg["jsonrpc"], "2.0");
    assert_eq!(msg["id"], 1);
    assert_eq!(msg["method"], "session/new");
    assert_eq!(msg["params"]["agentAlias"], "main");
}

#[test]
fn notification_roundtrip() {
    let line = notification("session/update", json!({"x":1}));
    let msg = parse_line(&line).expect("parse");
    assert_eq!(msg["method"], "session/update");
    assert!(msg.get("id").is_none());
}

#[test]
fn parse_rejects_garbage() {
    assert!(parse_line("").is_err());
    assert!(parse_line("not json").is_err());
}

#[test]
fn extracts_update_nested_shape() {
    let msg = json!({
        "jsonrpc":"2.0",
        "method":"session/update",
        "params":{"update":{"content":{"text":"hello"}}}
    });
    assert_eq!(session_update_text(&msg).as_deref(), Some("hello"));
}

#[test]
fn extracts_update_flat_shape() {
    let msg = json!({
        "jsonrpc":"2.0",
        "method":"session/update",
        "params":{"content":{"text":"world"}}
    });
    assert_eq!(session_update_text(&msg).as_deref(), Some("world"));
}

#[test]
fn agent_request_permission_cancelled() {
    let req = json!({
        "jsonrpc":"2.0","id":7,"method":"session/request_permission",
        "params":{}
    });
    let line = agent_request_response(&req).expect("response");
    let msg = parse_line(&line).expect("parse");
    assert_eq!(msg["id"], 7);
    assert_eq!(msg["result"]["outcome"]["outcome"], "cancelled");
}

#[test]
fn agent_request_unknown_method_errors() {
    let req = json!({"jsonrpc":"2.0","id":3,"method":"fs/read"});
    let msg = parse_line(&agent_request_response(&req).unwrap()).unwrap();
    assert_eq!(msg["error"]["code"], -32601);
}

#[test]
fn permission_request_extracts_options() {
    let req = json!({
        "jsonrpc":"2.0","id":9,"method":"session/request_permission",
        "params":{
            "title":"run shell command",
            "options":[
                {"optionId":"allow","name":"Allow once"},
                {"optionId":"deny","name":"Deny"}
            ]
        }
    });
    let p = permission_request(&req).expect("perm");
    assert_eq!(p.title, "run shell command");
    assert_eq!(p.options.len(), 2);
    assert_eq!(p.options[0].0, "allow");
    let line = permission_response(&p.id, Some("allow"));
    let msg = parse_line(&line).unwrap();
    assert_eq!(msg["result"]["outcome"]["optionId"], "allow");
    let line = permission_response(&p.id, None);
    let msg = parse_line(&line).unwrap();
    assert_eq!(msg["result"]["outcome"]["outcome"], "cancelled");
}

#[test]
fn permission_request_ignores_other_methods() {
    let n = json!({"jsonrpc":"2.0","method":"session/update","params":{}});
    assert!(permission_request(&n).is_none());
}

#[test]
fn agent_request_ignores_notifications_and_results() {
    let notif = json!({"jsonrpc":"2.0","method":"session/update","params":{}});
    assert!(agent_request_response(&notif).is_none());
    let resp = json!({"jsonrpc":"2.0","id":1,"result":{}});
    assert!(agent_request_response(&resp).is_none());
}

#[test]
fn ignores_non_update_and_empty() {
    let resp = json!({"jsonrpc":"2.0","id":1,"result":{}});
    assert_eq!(session_update_text(&resp), None);
    let empty = json!({
        "jsonrpc":"2.0","method":"session/update",
        "params":{"update":{"content":{"text":""}}}
    });
    assert_eq!(session_update_text(&empty), None);
}
