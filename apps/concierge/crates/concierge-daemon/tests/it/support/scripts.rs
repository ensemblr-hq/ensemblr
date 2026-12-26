//! The scripts of the fake `claude` that the daemon's tests and the CLI's
//! tests both run; the CLI's tests include this file by path.

/// Every session starts with the `initialize` handshake.
pub(crate) const HANDSHAKE: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
"#;

/// Reads the user's message, then streams "Hello" in two pieces and ends
/// the turn.
pub(crate) const REPLY: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"message_start","message":{"id":"m1","content":[]}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"lo"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Hello"}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Hello","session_id":"{{session_id}}"}
"#;
