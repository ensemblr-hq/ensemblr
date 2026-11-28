//! What a turn's end lets go of.

use ensemblr_harness::{Event, Turns};
use serde_json::{Value, json};

use super::{Output, Translator};
use crate::wire;

const THREAD: &str = "01a15d9d-9385-7c73-9d4b-e17628db38e0";

fn feed(translator: &mut Translator, message: &Value) -> Vec<Output> {
    translator.incoming(wire::parse(&message.to_string()).unwrap())
}

/// The tool each permission request in `outputs` asks about.
fn asked_tools(outputs: &[Output]) -> Vec<String> {
    outputs
        .iter()
        .filter_map(|output| match output {
            Output::Event(Event::PermissionRequest(request)) => Some(request.tool_name.clone()),
            _ => None,
        })
        .collect()
}

/// Checks that approval for a later item with the same ID describes a deletion
/// and carries no details from the interrupted turn's unfinished file change.
#[test]
fn a_file_change_its_turn_left_unfinished_is_forgotten() {
    let mut translator = Translator::new(None, json!({"type": "dangerFullAccess"}));
    translator.attach(THREAD.to_owned(), "gpt-sol".to_owned());
    translator.user_message("tidy up");
    feed(
        &mut translator,
        &json!({"method": "turn/started", "params": {"threadId": THREAD, "turn": {"id": "t"}}}),
    );
    let item = json!({"type": "fileChange", "id": "patch", "status": "inProgress", "changes": [
        {"path": "/w/new.md", "kind": {"type": "add"}, "diff": "hello\n"},
    ]});
    feed(
        &mut translator,
        &json!({"method": "item/started", "params": {"threadId": THREAD, "turnId": "t", "item": item}}),
    );
    feed(
        &mut translator,
        &json!({"method": "turn/completed", "params": {"threadId": THREAD,
            "turn": {"id": "t", "status": "interrupted"}}}),
    );

    let asked = feed(
        &mut translator,
        &json!({"id": 3, "method": "item/fileChange/requestApproval",
            "params": {"threadId": THREAD, "turnId": "t2", "itemId": "patch"}}),
    );
    assert_eq!(asked_tools(&asked), ["Bash"]);
}
