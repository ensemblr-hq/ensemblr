//! What a turn's end lets go of.

use ensemblr_harness::Turns;
use serde_json::{Value, json};

use super::steering_tests::{THREAD, translator};
use super::tests::asked as permission_requests;
use super::{Output, Translator};
use crate::wire;

fn feed(translator: &mut Translator, message: &Value) -> Vec<Output> {
    translator.incoming(wire::parse(&message.to_string()).unwrap())
}

/// Checks that approval for a later item with the same ID describes a deletion
/// and carries no details from the interrupted turn's unfinished file change.
#[test]
fn a_file_change_its_turn_left_unfinished_is_forgotten() {
    let mut translator = translator();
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
    let tools: Vec<String> = permission_requests(&asked)
        .into_iter()
        .map(|(tool, ..)| tool)
        .collect();
    assert_eq!(tools, ["Bash"]);
}
