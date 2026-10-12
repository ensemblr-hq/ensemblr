//! Filing Tasks through `concierge-client`: the title Claude Code makes or
//! the user gives, pinning, placing a Task in its list, moving it between
//! Projects, and deleting it.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::time::Duration;

use concierge_client::{
    Client, ClientError, FailureKind, TaskInfo, TaskListEvent, TaskStatus, TurnOutcome, Update,
};
use concierge_core::{ApprovalMode, ProjectId, TaskId};
use serde_json::Value;
use support::{
    Fake, HANDSHAKE, Harness, PATIENCE, REPLY, eventually, turn_finished, updates_until,
};
use tokio::time::{sleep, timeout};

/// Reads the message, starts the answer, then takes a second before it
/// ends the turn and reads what came after the message.
const SLOW_REPLY: &str = r#"<
> {"type":"stream_event","event":{"type":"message_start","message":{"id":"m1","content":[]}},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
sleep 1
> {"type":"result","subtype":"success","is_error":false,"result":"Hel","session_id":"{{session_id}}"}
"#;

/// Sends `text` to `task` and waits for the turn to end.
async fn turn(client: &Client, task: TaskId, text: &str) -> Vec<Update> {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await
}

async fn info(client: &Client, task: TaskId) -> TaskInfo {
    client
        .list_tasks(true)
        .await
        .unwrap()
        .into_iter()
        .find(|info| info.id == task)
        .expect("the Task is listed")
}

/// Waits until `task` has `title`, failing the test if it doesn't in time.
async fn until_titled(client: &Client, task: TaskId, title: &str) {
    let titled = timeout(PATIENCE, async {
        while info(client, task).await.title.as_deref() != Some(title) {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(
        titled.is_ok(),
        "expected {title:?}, the Task is titled {:?}",
        info(client, task).await.title
    );
}

/// Waits until `task` knows its `claude` ended, failing the test if it
/// doesn't in time.
async fn until_failed(client: &Client, task: TaskId) {
    let failed = timeout(PATIENCE, async {
        while !matches!(info(client, task).await.status, TaskStatus::Failed { .. }) {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(
        failed.is_ok(),
        "expected the Task to fail, it is {:?}",
        info(client, task).await.status
    );
}

/// The title requests the daemon wrote to every `claude`.
fn title_requests(harness: &Harness) -> Vec<Value> {
    harness
        .stdin()
        .into_iter()
        .filter(|line| line["request"]["subtype"] == "generate_session_title")
        .collect()
}

fn refused_as(error: &ClientError, kind: FailureKind) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == kind)
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_codes_title_replaces_the_first_line_once() {
    let scenario = format!("{HANDSHAKE}{REPLY}{REPLY}");
    let harness = Harness::with(&Fake {
        scenario: &scenario,
        title: Some("Saying hello"),
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    turn(&client, task.id, "hello there\nand more").await;
    until_titled(&client, task.id, "Saying hello").await;
    turn(&client, task.id, "again").await;

    let asked = title_requests(&harness);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["request"]["description"], "hello there\nand more");
    assert_eq!(asked[0]["request"]["persist"], true);
    assert_eq!(
        info(&client, task.id).await.title.as_deref(),
        Some("Saying hello")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_title_the_first_claude_had_no_time_for_is_asked_of_the_next() {
    // The first `claude` ends its turn and exits before it reads the
    // title request.
    let first = format!("{HANDSHAKE}{REPLY}exit 0\n");
    let harness = Harness::with(&Fake {
        scenario: &first,
        title: Some("Saying hello"),
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    turn(&client, task.id, "hello").await;
    // Its turn ends a moment before it does. Until the Task has seen it
    // end, a message still goes to it, as the next test shows.
    until_failed(&client, task.id).await;
    harness.play(&format!("{HANDSHAKE}{REPLY}"));
    turn(&client, task.id, "again").await;
    until_titled(&client, task.id, "Saying hello").await;

    let asked = title_requests(&harness);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["request"]["description"], "hello");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_title_is_asked_of_the_claude_after_one_that_ended_with_a_message_unread() {
    // The first `claude` ends its turn, then takes a second to exit, and
    // reads neither the title request nor the message sent meanwhile.
    let first = format!("{HANDSHAKE}{REPLY}sleep 1\nexit 0\n");
    let harness = Harness::with(&Fake {
        scenario: &first,
        title: Some("Saying hello"),
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    turn(&client, task.id, "hello").await;
    harness.play(&format!("{HANDSHAKE}{REPLY}{REPLY}"));
    // The next `claude` takes the message the first never read, whether
    // it went to the first or, on a slow machine, straight to the next.
    let again = turn(&client, task.id, "again").await;
    turn(&client, task.id, "once more").await;
    assert_eq!(
        again.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        }),
        "{again:?}"
    );
    until_titled(&client, task.id, "Saying hello").await;

    let asked = title_requests(&harness);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["request"]["description"], "hello");
}

#[tokio::test(flavor = "multi_thread")]
async fn without_claude_codes_title_the_first_line_stays() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    turn(&client, task.id, "  \nhello there\nand more").await;
    eventually(|| !title_requests(&harness).is_empty()).await;
    // The fake turns the request down as soon as it reads it.
    sleep(Duration::from_millis(300)).await;

    assert_eq!(
        info(&client, task.id).await.title.as_deref(),
        Some("hello there")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_title_the_user_gives_wins_over_one_claude_code_is_still_making() {
    let scenario = format!("{HANDSHAKE}{SLOW_REPLY}");
    let harness = Harness::with(&Fake {
        scenario: &scenario,
        title: Some("A title from Claude Code"),
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    // Claude is answering, so the title request went out with the message.
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    client
        .rename_task(task.id, "My own title".to_owned())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    eventually(|| !title_requests(&harness).is_empty()).await;
    sleep(Duration::from_millis(300)).await;

    assert_eq!(
        info(&client, task.id).await.title.as_deref(),
        Some("My own title")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_the_user_named_first_keeps_the_name_and_asks_for_no_title() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let created = info(&client, task.id).await.last_activity;

    client
        .rename_task(task.id, "  Taxes\n 2026 ".to_owned())
        .await
        .unwrap();
    let blank = client.rename_task(task.id, " \n ".to_owned()).await;
    let long = client.rename_task(task.id, "x".repeat(201)).await;
    let renamed = info(&client, task.id).await;
    turn(&client, task.id, "hello").await;

    assert!(refused_as(&blank.unwrap_err(), FailureKind::InvalidRequest));
    assert!(refused_as(&long.unwrap_err(), FailureKind::InvalidRequest));
    assert_eq!(renamed.title.as_deref(), Some("Taxes 2026"));
    // Naming a Task isn't working in it.
    assert_eq!(renamed.last_activity, created);
    assert_eq!(
        info(&client, task.id).await.title.as_deref(),
        Some("Taxes 2026")
    );
    assert_eq!(title_requests(&harness), Vec::<Value>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn pinned_tasks_keep_the_order_they_are_given() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let mut tasks = Vec::new();
    for _ in 0..3 {
        tasks.push(client.create_task(ApprovalMode::Ask).await.unwrap().id);
    }
    let [first, second, third] = tasks[..] else {
        unreachable!("three Tasks were made")
    };
    let pinned_order = async || {
        let mut pinned: Vec<(i64, TaskId)> = client
            .list_tasks(false)
            .await
            .unwrap()
            .into_iter()
            .filter_map(|info| Some((info.pinned?, info.id)))
            .collect();
        pinned.sort_unstable();
        pinned.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
    };
    let activity = info(&client, first).await.last_activity;

    client.pin_task(first, None).await.unwrap();
    client.pin_task(second, None).await.unwrap();
    client.pin_task(third, Some(first)).await.unwrap();
    assert_eq!(pinned_order().await, [third, first, second]);

    client.pin_task(second, Some(third)).await.unwrap();
    assert_eq!(pinned_order().await, [second, third, first]);

    // Placed above itself, a pinned Task stays where it is.
    client.pin_task(third, Some(third)).await.unwrap();
    assert_eq!(pinned_order().await, [second, third, first]);

    client.unpin_task(third).await.unwrap();
    client.unpin_task(third).await.unwrap();
    assert_eq!(pinned_order().await, [second, first]);
    assert_eq!(info(&client, first).await.last_activity, activity);

    let unknown: TaskId = "0190f0e2-6c1e-7b1a-9f00-00000000dead".parse().unwrap();
    let refused = client.pin_task(unknown, None).await.unwrap_err();
    assert!(refused_as(&refused, FailureKind::UnknownTask));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_moves_resumes_its_session_in_its_new_place() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    turn(&client, task.id, "first").await;
    let session = harness
        .arguments()
        .iter()
        .find_map(|argument| argument.strip_prefix("--session-id="))
        .unwrap()
        .to_owned();
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();

    client.move_task(task.id, Some(project.id)).await.unwrap();
    assert_eq!(info(&client, task.id).await.project, Some(project.id));
    turn(&client, task.id, "second").await;
    assert_eq!(
        harness.working_directory(),
        harness.project_directory(project.id)
    );
    assert!(
        harness.arguments().contains(&format!("--resume={session}")),
        "{:?}",
        harness.arguments()
    );

    client.move_task(task.id, None).await.unwrap();
    turn(&client, task.id, "third").await;
    assert_eq!(info(&client, task.id).await.project, None);
    assert_eq!(harness.working_directory(), harness.home());

    let unknown: ProjectId = "0190f0e2-6c1e-7b1a-9f00-00000000beef".parse().unwrap();
    let refused = client.move_task(task.id, Some(unknown)).await.unwrap_err();
    assert!(refused_as(&refused, FailureKind::UnknownProject));
}

#[tokio::test(flavor = "multi_thread")]
async fn unpinned_tasks_take_the_place_they_are_dropped_in() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let mut tasks = Vec::new();
    for _ in 0..3 {
        tasks.push(client.create_task(ApprovalMode::Ask).await.unwrap().id);
    }
    let [first, second, third] = tasks[..] else {
        unreachable!("three Tasks were made")
    };
    // The list of Tasks outside any Project: the highest place first.
    let order = async || {
        let mut listed: Vec<(i64, TaskId)> = client
            .list_tasks(false)
            .await
            .unwrap()
            .into_iter()
            .filter(|info| info.pinned.is_none() && info.project.is_none())
            .map(|info| (-info.place, info.id))
            .collect();
        listed.sort_unstable();
        listed.into_iter().map(|(_, id)| id).collect::<Vec<_>>()
    };
    // The newest starts on top.
    assert_eq!(order().await, [third, second, first]);
    let activity = info(&client, first).await.last_activity;

    client.place_task(first, third, false).await.unwrap();
    assert_eq!(order().await, [first, third, second]);
    client.place_task(third, second, true).await.unwrap();
    assert_eq!(order().await, [first, second, third]);
    // Next to itself, a Task stays where it is.
    client.place_task(second, second, true).await.unwrap();
    assert_eq!(order().await, [first, second, third]);
    assert_eq!(info(&client, first).await.last_activity, activity);

    // Writing in a Task brings it back to the top.
    turn(&client, third, "hello").await;
    assert_eq!(order().await, [third, first, second]);

    // A pinned Task isn't in the list.
    client.pin_task(first, None).await.unwrap();
    let refused = client.place_task(second, first, false).await.unwrap_err();
    assert!(refused_as(&refused, FailureKind::InvalidRequest));

    // A pinned Task, or one in another Project, joins the list on the way.
    let project = client.create_project("Taxes", Vec::new()).await.unwrap().id;
    client.move_task(second, Some(project)).await.unwrap();
    assert_eq!(order().await, [third]);
    client.place_task(first, third, true).await.unwrap();
    client.place_task(second, third, false).await.unwrap();
    assert_eq!(order().await, [second, third, first]);
    assert_eq!(info(&client, first).await.pinned, None);
    assert_eq!(info(&client, second).await.project, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_deleted_task_is_gone_from_the_list_search_and_disk() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    let kept = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    turn(&client, task, "the invoice from Basel").await;
    assert_eq!(client.search("Basel", 10).await.unwrap().len(), 1);
    let scratch = harness.scratch(task);
    std::fs::create_dir_all(&scratch).unwrap();
    std::fs::write(scratch.join("notes.md"), "Basel").unwrap();
    let mut list = client.subscribe_task_list().await.unwrap();
    let mut subscription = client.subscribe_task(task).await.unwrap();

    client.delete_task(task).await.unwrap();

    let listed: Vec<TaskId> = client
        .list_tasks(true)
        .await
        .unwrap()
        .into_iter()
        .map(|info| info.id)
        .collect();
    assert_eq!(listed, [kept]);
    assert_eq!(client.search("Basel", 10).await.unwrap(), Vec::new());
    assert!(!scratch.exists());
    let deleted = timeout(PATIENCE, async {
        loop {
            if let TaskListEvent::Deleted(gone) = list.next().await.unwrap() {
                return gone;
            }
        }
    })
    .await
    .expect("the Task list to hear of the deletion");
    assert_eq!(deleted, task);
    let told = updates_until(&mut subscription, |update| {
        matches!(update, Update::TaskDeleted { .. })
    })
    .await;
    assert_eq!(told.last(), Some(&Update::TaskDeleted { task }));

    for refused in [
        client.history(task, None, 10).await.unwrap_err(),
        client
            .send_message(task, "again", Vec::new())
            .await
            .unwrap_err(),
        client.delete_task(task).await.unwrap_err(),
    ] {
        assert!(refused_as(&refused, FailureKind::UnknownTask), "{refused}");
    }

    // It stays deleted after the daemon restarts and rebuilds what it shows.
    drop((list, subscription, client));
    let mut harness = harness;
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let listed: Vec<TaskId> = client
        .list_tasks(true)
        .await
        .unwrap()
        .into_iter()
        .map(|info| info.id)
        .collect();
    assert_eq!(listed, [kept]);
    assert_eq!(client.search("Basel", 10).await.unwrap(), Vec::new());
}
