//! Detaching a Folder stops a turn at work that loses it, as making it read
//! only does, and leaves every other turn alone (ADR 0297).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::Path;

use crate::support::{
    Gate, HANDSHAKE, Harness, OBEYS_THE_INTERRUPT, REPLY, directory, notices, start_turn,
    turn_finished, updates_until,
};
use concierge_client::{
    Client, EntryKind, FolderTarget, NoticeRemedy, TaskSubscription, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, ProjectId, TaskId};

/// What starts a turn: Claude Code's `init`, then the first of the answer.
const BEGIN: &str = r#"> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#;

/// What ends a turn: the whole answer and the result.
const END: &str = r#"> {"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Hello"}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Hello","session_id":"{{session_id}}"}
"#;

/// A turn that works until it is interrupted.
fn until_stopped() -> String {
    format!("{HANDSHAKE}<\n{BEGIN}{OBEYS_THE_INTERRUPT}")
}

/// A new Task at `level`, in `project` or none, with `folder` of its own if
/// there is one.
async fn task(
    client: &Client,
    level: AccessLevel,
    project: Option<ProjectId>,
    folder: Option<&Path>,
) -> TaskId {
    let folders = folder.map(Path::to_owned).into_iter().collect();
    client
        .create_task_at(level, ApprovalMode::Auto, project, folders)
        .await
        .unwrap()
        .id
}

/// Waits for the turn `subscription` follows to be interrupted, and for the
/// history of `task` to say that `folder` was detached.
async fn stopped_for(
    client: &Client,
    task: TaskId,
    subscription: &mut TaskSubscription,
    folder: &Path,
) {
    let updates = updates_until(subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    updates_until(subscription, |update| {
        matches!(update, Update::Entry { entry } if matches!(entry.kind, EntryKind::Notice { .. }))
    })
    .await;
    assert_eq!(
        notices(client, task).await,
        [(
            format!("Claude stopped because {} was detached.", folder.display()),
            Some(NoticeRemedy::Continue)
        )]
    );
}

/// Whether the last `claude` was given `folder`.
fn was_given(harness: &Harness, folder: &Path) -> bool {
    harness
        .arguments()
        .contains(&format!("--add-dir={}", folder.display()))
}

#[tokio::test(flavor = "multi_thread")]
async fn detaching_a_folder_stops_the_turn_and_continue_starts_without_it() {
    let harness = Harness::sandboxed(&until_stopped());
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let task = task(&client, AccessLevel::FullAccess, None, Some(&photos)).await;
    let mut subscription = start_turn(&client, task, "start").await;
    assert!(was_given(&harness, &photos));

    client.detach_folder(task, &photos).await.unwrap();

    stopped_for(&client, task, &mut subscription, &photos).await;

    harness.play(&format!("{HANDSHAKE}{REPLY}"));
    client
        .send_message(task, "Continue", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    assert!(!was_given(&harness, &photos));
}

/// The Project's change reaches each Task after the request is answered. A
/// later request to a Task is answered only once it has taken that change in.
#[tokio::test(flavor = "multi_thread")]
async fn detaching_a_projects_folder_stops_only_the_working_tasks_that_lose_it() {
    let gate = Gate::new();
    let harness = Harness::sandboxed(&until_stopped());
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let project = client
        .create_project("Album", vec![photos.clone()])
        .await
        .unwrap()
        .id;
    let loses = task(&client, AccessLevel::HomeAccess, Some(project), None).await;
    let keeps = task(
        &client,
        AccessLevel::FullAccess,
        Some(project),
        Some(&photos),
    )
    .await;
    let sandboxed = task(&client, AccessLevel::Sandboxed, Some(project), None).await;
    let mut losing = start_turn(&client, loses, "start").await;
    harness.play(&format!("{HANDSHAKE}<\n{BEGIN}{}{END}", gate.wait()));
    let mut kept = [
        (keeps, start_turn(&client, keeps, "start").await),
        (sandboxed, start_turn(&client, sandboxed, "start").await),
    ];

    client
        .detach_project_folder(project, &photos)
        .await
        .unwrap();

    stopped_for(&client, loses, &mut losing, &photos).await;
    for (task, _) in &kept {
        client
            .set_approval_mode(*task, ApprovalMode::Auto)
            .await
            .unwrap();
    }
    gate.open();
    for (task, subscription) in &mut kept {
        let updates = updates_until(subscription, turn_finished).await;
        assert_eq!(
            updates.last(),
            Some(&Update::TurnFinished {
                outcome: TurnOutcome::Completed
            })
        );
        assert_eq!(notices(&client, *task).await, []);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_the_tasks_project_has_too_can_be_detached_while_claude_works() {
    let gate = Gate::new();
    let harness = Harness::sandboxed(&format!("{HANDSHAKE}<\n{BEGIN}{}{END}", gate.wait()));
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let project = client
        .create_project("Album", vec![photos.clone()])
        .await
        .unwrap()
        .id;
    let task = task(
        &client,
        AccessLevel::FullAccess,
        Some(project),
        Some(&photos),
    )
    .await;
    let mut subscription = start_turn(&client, task, "start").await;

    client.detach_folder(task, &photos).await.unwrap();
    gate.open();

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    assert_eq!(notices(&client, task).await, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_is_not_working_gets_no_notice_of_a_detached_folder() {
    let harness = Harness::sandboxed(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let task = task(&client, AccessLevel::FullAccess, None, Some(&photos)).await;
    let mut subscription = start_turn(&client, task, "start").await;
    updates_until(&mut subscription, turn_finished).await;

    client.detach_folder(task, &photos).await.unwrap();

    assert_eq!(notices(&client, task).await, []);
    client
        .send_message(task, "again", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    assert!(!was_given(&harness, &photos));
}

/// Starts a turn on `task` that works until `gate` opens, or is interrupted.
async fn gated_turn(
    harness: &Harness,
    client: &Client,
    task: TaskId,
    gate: &Gate,
) -> TaskSubscription {
    harness.play(&format!("{HANDSHAKE}<\n{BEGIN}{}{END}", gate.wait()));
    start_turn(client, task, "start").await
}

/// Opens `gate` once `task` has taken in the requests before, and checks the
/// turn runs to its end with no Notice.
async fn ran_to_the_end(
    client: &Client,
    task: TaskId,
    subscription: &mut TaskSubscription,
    gate: &Gate,
) {
    client
        .set_approval_mode(task, ApprovalMode::Auto)
        .await
        .unwrap();
    gate.open();
    let updates = updates_until(subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    assert_eq!(notices(client, task).await, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_attached_and_detached_during_the_turn_stops_nothing() {
    let gate = Gate::new();
    let harness = Harness::sandboxed("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let task = task(&client, AccessLevel::FullAccess, None, None).await;
    let mut subscription = gated_turn(&harness, &client, task, &gate).await;

    client.attach_folder(task, &photos).await.unwrap();
    client.detach_folder(task, &photos).await.unwrap();

    ran_to_the_end(&client, task, &mut subscription, &gate).await;
}

/// Maps the Folder attached to `task` as `folder` to `here` on this Machine.
async fn map(client: &Client, task: TaskId, folder: &Path, here: &Path) {
    client
        .map_folder(
            FolderTarget::Task { id: task },
            folder,
            Some(here.to_owned()),
        )
        .await
        .unwrap();
}

/// The attached paths nest, but this Machine has them in unrelated places, so
/// detaching the inner one takes its place away.
#[tokio::test(flavor = "multi_thread")]
async fn a_nested_folder_this_machine_has_elsewhere_is_lost_with_its_detach() {
    let harness = Harness::sandboxed(&until_stopped());
    let client = harness.client().await;
    let outer = directory(&harness, "Photos");
    let inner = directory(&harness, "Photos/2024");
    let task = task(&client, AccessLevel::FullAccess, None, Some(&outer)).await;
    client.attach_folder(task, &inner).await.unwrap();
    map(&client, task, &outer, &directory(&harness, "Pictures")).await;
    map(&client, task, &inner, &directory(&harness, "Camera")).await;
    let mut subscription = start_turn(&client, task, "start").await;

    client.detach_folder(task, &inner).await.unwrap();

    stopped_for(&client, task, &mut subscription, &inner).await;
}

/// The attached paths are unrelated, but this Machine has one inside the
/// other, so detaching the inner one takes nothing away.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_this_machine_has_inside_another_stays_with_its_detach() {
    let gate = Gate::new();
    let harness = Harness::sandboxed("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let camera = directory(&harness, "Camera");
    let task = task(&client, AccessLevel::FullAccess, None, Some(&photos)).await;
    client.attach_folder(task, &camera).await.unwrap();
    map(
        &client,
        task,
        &camera,
        &directory(&harness, "Photos/Camera"),
    )
    .await;
    let mut subscription = gated_turn(&harness, &client, task, &gate).await;

    client.detach_folder(task, &camera).await.unwrap();

    ran_to_the_end(&client, task, &mut subscription, &gate).await;
}

/// The agent's place is judged on every detach, so a Folder detached while a
/// Folder around it covered it is lost once that one goes too.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_covered_when_detached_is_lost_with_the_folder_around_it() {
    let gate = Gate::new();
    let harness = Harness::sandboxed("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let raw = directory(&harness, "Photos/raw");
    let task = task(&client, AccessLevel::FullAccess, None, Some(&raw)).await;
    let mut subscription = gated_turn(&harness, &client, task, &gate).await;

    client.attach_folder(task, &photos).await.unwrap();
    client.detach_folder(task, &raw).await.unwrap();
    assert_eq!(notices(&client, task).await, []);
    client.detach_folder(task, &photos).await.unwrap();

    stopped_for(&client, task, &mut subscription, &raw).await;
}

/// Takes off this Machine the Folder attached to `task` itself as `folder`.
async fn unmap(client: &Client, task: TaskId, folder: &Path) {
    client
        .map_folder(FolderTarget::Task { id: task }, folder, None)
        .await
        .unwrap();
}

/// Taking a Folder off this Machine waits for the next message, but the next
/// detach takes it along, which is the safe side (ADR 0297).
#[tokio::test(flavor = "multi_thread")]
async fn a_detach_takes_along_a_folder_this_machine_has_mapped_away() {
    let gate = Gate::new();
    let harness = Harness::sandboxed("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let camera = directory(&harness, "Camera");
    let elsewhere = directory(&harness, "Elsewhere");
    let task = task(&client, AccessLevel::FullAccess, None, Some(&camera)).await;
    let mut subscription = gated_turn(&harness, &client, task, &gate).await;

    map(&client, task, &camera, &elsewhere).await;
    client.attach_folder(task, &photos).await.unwrap();
    assert_eq!(notices(&client, task).await, []);
    client.detach_folder(task, &photos).await.unwrap();

    stopped_for(&client, task, &mut subscription, &photos).await;
}

/// The Task's own copy of the Folder is still attached, but this Machine only
/// has its Project's, so detaching the Project's takes the place away.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_this_machine_only_has_through_the_project_is_lost_with_its_detach() {
    let harness = Harness::sandboxed(&until_stopped());
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let project = client
        .create_project("Album", vec![photos.clone()])
        .await
        .unwrap()
        .id;
    let task = task(
        &client,
        AccessLevel::FullAccess,
        Some(project),
        Some(&photos),
    )
    .await;
    unmap(&client, task, &photos).await;
    let mut subscription = start_turn(&client, task, "start").await;
    assert!(was_given(&harness, &photos));

    client
        .detach_project_folder(project, &photos)
        .await
        .unwrap();

    stopped_for(&client, task, &mut subscription, &photos).await;
}

/// The Project's Folder stays covered when it is detached and is lost with the
/// Folder around it, though the Task's own copy of it, which this Machine
/// doesn't have, stays attached.
#[tokio::test(flavor = "multi_thread")]
async fn a_covered_project_folder_is_lost_while_an_unmapped_copy_stays() {
    let gate = Gate::new();
    let harness = Harness::sandboxed("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let raw = directory(&harness, "Photos/raw");
    let project = client
        .create_project("Album", vec![raw.clone()])
        .await
        .unwrap()
        .id;
    let task = task(&client, AccessLevel::FullAccess, Some(project), Some(&raw)).await;
    unmap(&client, task, &raw).await;
    let mut subscription = gated_turn(&harness, &client, task, &gate).await;

    client.attach_folder(task, &photos).await.unwrap();
    client.detach_project_folder(project, &raw).await.unwrap();
    client
        .set_approval_mode(task, ApprovalMode::Auto)
        .await
        .unwrap();
    assert_eq!(notices(&client, task).await, []);
    client.detach_folder(task, &photos).await.unwrap();

    stopped_for(&client, task, &mut subscription, &photos).await;
}
