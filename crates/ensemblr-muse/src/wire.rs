//! MSP on the wire: JSON-RPC 2.0 lines, and the `commandId` every command
//! carries. Lines are read with [`ensemblr_harness::rpc::parse`].

use ensemblr_harness::rpc;
use serde_json::{Value, json};
use uuid::Uuid;

/// One line of MSP: `message` with the `jsonrpc` member Muse requires.
///
/// Takes a JSON object and returns it as text, without a newline.
pub(crate) fn line(mut message: Value) -> String {
    if let Value::Object(members) = &mut message {
        members.insert("jsonrpc".to_owned(), "2.0".into());
    }
    message.to_string()
}

/// The line of the request `id` for `method` with `params`.
pub(crate) fn request(id: u64, method: &str, params: Value) -> String {
    line(rpc::request(id, method, params))
}

/// The line of the notification `method`, with empty params.
pub(crate) fn notification(method: &str) -> String {
    line(json!({"method": method, "params": {}}))
}

/// The line answering the server's request `id` with `result`.
pub(crate) fn reply(id: &Value, result: Value) -> String {
    line(rpc::reply(id, result))
}

/// The line refusing the server's request `id` with `code` and `message`.
pub(crate) fn error_reply(id: &Value, code: i64, message: &str) -> String {
    line(rpc::error_reply(id, code, message))
}

/// A new `UUIDv7` for a command's `commandId` or a new session's id; Muse
/// refuses a `UUIDv4` for either.
pub(crate) fn command_id() -> String {
    Uuid::now_v7().to_string()
}

/// `params` of a command: the object with a new `commandId` added. Anything
/// but an object is returned as it is.
pub(crate) fn command(mut params: Value) -> Value {
    if let Value::Object(members) = &mut params {
        members.insert("commandId".to_owned(), command_id().into());
    }
    params
}

/// The `initialize` params asking for `capabilities`, with the experimental
/// API on, which the wire hook and the sign-in need.
pub(crate) fn initialize_params(capabilities: &[&str]) -> Value {
    json!({
        "clientInfo": {"name": "ensemblr", "version": env!("CARGO_PKG_VERSION")},
        "capabilities": {
            "experimentalApi": true,
            "requestedCapabilities": capabilities,
        },
    })
}

/// Returns `params`, an object, with `name` set to `value`.
pub(crate) fn with(mut params: Value, name: &str, value: impl Into<Value>) -> Value {
    if let Some(fields) = params.as_object_mut() {
        fields.insert(name.to_owned(), value.into());
    }
    params
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use uuid::Uuid;

    use super::{command, error_reply, initialize_params, notification, reply, request};

    /// Parses outgoing JSON `line` for protocol assertions.
    fn read(line: &str) -> Value {
        serde_json::from_str(line).unwrap()
    }

    #[test]
    fn every_line_says_json_rpc_2() {
        assert_eq!(
            read(&request(3, "account/read", json!({}))),
            json!({"jsonrpc": "2.0", "id": 3, "method": "account/read", "params": {}})
        );
        assert_eq!(
            read(&notification("initialized")),
            json!({"jsonrpc": "2.0", "method": "initialized", "params": {}})
        );
        assert_eq!(
            read(&reply(&json!("a"), json!({"answer": "deny"}))),
            json!({"jsonrpc": "2.0", "id": "a", "result": {"answer": "deny"}})
        );
        assert_eq!(
            read(&error_reply(&json!(1), -32601, "no")),
            json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32601, "message": "no"}})
        );
    }

    #[test]
    fn a_command_gets_its_own_v7_id() {
        let first = command(json!({"sessionId": "s"}));
        let second = command(json!({"sessionId": "s"}));

        let id: Uuid = first["commandId"].as_str().unwrap().parse().unwrap();
        assert_eq!(id.get_version_num(), 7);
        assert_ne!(first["commandId"], second["commandId"]);
        assert_eq!(first["sessionId"], "s");
    }

    #[test]
    fn initialize_asks_for_the_experimental_api() {
        let params = initialize_params(&["sessionMcp"]);

        assert_eq!(params["capabilities"]["experimentalApi"], true);
        assert_eq!(
            params["capabilities"]["requestedCapabilities"],
            json!(["sessionMcp"])
        );
    }
}
