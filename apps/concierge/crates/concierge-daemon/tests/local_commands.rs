//! Slash commands Claude Code runs itself, such as `/mcp`: their turn ends
//! on their result though Claude Code never replays the message, and what
//! they print is a command's output, not a message from Claude. Driven
//! through `concierge-client` with the fake `claude` from phase 2.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{Author, EntryKind, TaskStatus, TurnOutcome, Update};
use concierge_core::ApprovalMode;
use support::{HANDSHAKE, Harness, REPLY, turn_finished, updates_until};

/// What Claude Code 2.1.296 writes for `/mcp`: it takes the message without
/// replaying it, then sends the turn's `init`, a synthetic answer that
/// names the command, and a result that names it too.
const MCP: &str = r#"<!
> {"type":"system","subtype":"init","session_id":"{{session_id}}","slash_commands":["mcp","doctor"],"terminal_slash_commands":["doctor"]}
> {"type":"assistant","message":{"model":"<synthetic>","role":"assistant","stop_reason":"end_turn","content":[{"type":"text","text":"21 MCP server(s): 18 connected, 1 connecting, 2 not connected, 0 disabled."}],"usage":{"input_tokens":0,"output_tokens":0}},"parent_tool_use_id":null,"local_command_run":{"command":"mcp","args":""},"session_id":"{{session_id}}"}
> {"type":"result","subtype":"success","is_error":false,"num_turns":0,"result":"21 MCP server(s): 18 connected, 1 connecting, 2 not connected, 0 disabled.","local_command":"mcp","session_id":"{{session_id}}"}
"#;

const OUTPUT: &str = "21 MCP server(s): 18 connected, 1 connecting, 2 not connected, 0 disabled.";

fn is_idle(update: &Update) -> bool {
    *update
        == Update::Status {
            status: TaskStatus::Idle,
        }
}

fn completed(updates: &[Update]) -> bool {
    updates.contains(&Update::TurnFinished {
        outcome: TurnOutcome::Completed,
    })
}

fn claude_said(updates: &[Update]) -> Vec<String> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::Entry { entry } => match &entry.kind {
                EntryKind::Message {
                    author: Author::Claude,
                    text,
                    ..
                } => Some(text.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_local_command_ends_its_turn_on_its_result_and_shows_its_output_not_a_message() {
    let harness = Harness::start(&format!("{HANDSHAKE}{MCP}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "/mcp", Vec::new())
        .await
        .unwrap();
    let command_turn = updates_until(&mut subscription, is_idle).await;

    assert!(completed(&command_turn), "{command_turn:?}");
    assert!(
        command_turn.iter().any(|update| matches!(
            update,
            Update::Entry { entry } if entry.kind == EntryKind::CommandOutput {
                command: Some("mcp".to_owned()),
                text: OUTPUT.to_owned(),
            }
        )),
        "{command_turn:?}"
    );
    assert_eq!(claude_said(&command_turn), Vec::<String>::new());
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].status, TaskStatus::Idle);

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    let next_turn = updates_until(&mut subscription, turn_finished).await;

    assert!(completed(&next_turn), "{next_turn:?}");
    assert_eq!(claude_said(&next_turn), ["Hello"]);
    assert_eq!(harness.started().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn commands_that_only_work_in_the_terminal_are_marked_in_the_options() {
    let harness = Harness::start(&format!("{HANDSHAKE}{MCP}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "/mcp", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, is_idle).await;
    let again = client.subscribe_task(task.id).await.unwrap();

    let marked: Vec<(String, bool)> = again
        .state()
        .options
        .commands
        .iter()
        .map(|command| (command.name.clone(), command.terminal_only))
        .collect();
    assert!(marked.contains(&("doctor".to_owned(), true)), "{marked:?}");
    assert!(marked.contains(&("mcp".to_owned(), false)), "{marked:?}");
}
