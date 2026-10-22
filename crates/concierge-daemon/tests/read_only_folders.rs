//! Read-only Folders (ADR 0093) driven through `concierge-client` with the
//! fake `claude`: a Task's and a Project's Folders can be read only, a Task
//! can't write what its Project keeps read only, and a Folder that becomes
//! read only stops a turn while one that becomes writable waits for it
//! (ADR 0083).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::path::PathBuf;

use concierge_client::{
    AutomationSpec, Client, ClientError, EntryKind, FailureKind, FolderTarget, NoticeRemedy,
    TaskInfo, TaskSubscription, TriggerSpec, TurnOutcome, Update, WaitingChange,
};
use concierge_core::{AccessLevel, ApprovalMode, FolderMode, TaskId};
use support::{Fake, Gate, HANDSHAKE, Harness, REPLY, turn_finished, updates_until};

/// What starts a turn: Claude Code's `init`, then the first of the answer.
const BEGIN: &str = r#"> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#;

/// What ends a turn: the whole answer and the result.
const END: &str = r#"> {"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Hello"}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Hello","session_id":"{{session_id}}"}
"#;

/// After [`BEGIN`], waits for an interrupt and obeys it.
const OBEYS_THE_INTERRUPT: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

/// A daemon whose `claude` plays `scenario`, with a stand-in sandbox, so
/// a Task with a read-only Folder starts at any Access level.
fn harness(scenario: &str) -> Harness {
    Harness::with(&Fake {
        scenario,
        sandbox: true,
        ..Fake::default()
    })
}

/// A new directory called `name` in the harness's, as the daemon names it.
fn directory(harness: &Harness, name: &str) -> PathBuf {
    let path = harness.directory.path().join(name);
    fs::create_dir(&path).unwrap();
    fs::canonicalize(path).unwrap()
}

async fn task_info(client: &Client, task: TaskId) -> TaskInfo {
    client
        .list_tasks(false)
        .await
        .unwrap()
        .into_iter()
        .find(|info| info.id == task)
        .unwrap()
}

fn refused_as(error: &ClientError, kind: FailureKind) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == kind)
}

/// Sends `text` to `task` and waits until Claude is answering it.
async fn start_turn(client: &Client, task: TaskId, text: &str) -> TaskSubscription {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    subscription
}

/// The notices in `task`'s history, with their remedies.
async fn notices(client: &Client, task: TaskId) -> Vec<(String, Option<NoticeRemedy>)> {
    client
        .history(task, None, 100)
        .await
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::Notice { text, remedy } => Some((text, remedy)),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_attached_read_only_is_read_only_in_the_task_and_its_history() {
    let harness = harness("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();

    client
        .attach_folder_as(task.id, &photos, FolderMode::ReadOnly)
        .await
        .unwrap();

    let info = task_info(&client, task.id).await;
    assert_eq!(info.folders, std::slice::from_ref(&photos));
    assert_eq!(info.read_only, std::slice::from_ref(&photos));
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert!(history.iter().any(|entry| entry.kind
        == EntryKind::FolderAttached {
            path: photos.clone(),
            read_only: true,
        }));

    // Attaching it again read and write changes its mode.
    client.attach_folder(task.id, &photos).await.unwrap();

    assert_eq!(
        task_info(&client, task.id).await.read_only,
        Vec::<PathBuf>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_keeps_its_read_only_folders_until_they_become_writable() {
    let harness = harness("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let notes = directory(&harness, "Notes");

    let project = client
        .create_project_reading("Album", vec![photos.clone()], vec![photos.clone()])
        .await
        .unwrap();
    let attached = client
        .attach_project_folder_as(project.id, &notes, FolderMode::ReadOnly)
        .await
        .unwrap();

    assert_eq!(project.read_only, std::slice::from_ref(&photos));
    assert_eq!(attached.read_only, [photos.clone(), notes.clone()]);

    client
        .set_folder_mode(
            FolderTarget::Project { id: project.id },
            &photos,
            FolderMode::ReadAndWrite,
        )
        .await
        .unwrap();

    let listed = client.list_projects().await.unwrap();
    assert_eq!(listed[0].read_only, [notes]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_can_make_a_project_folder_read_only_for_itself_alone() {
    let harness = harness("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let project = client
        .create_project("Album", vec![photos.clone()])
        .await
        .unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();

    client
        .set_folder_mode(
            FolderTarget::Task { id: task.id },
            &photos,
            FolderMode::ReadOnly,
        )
        .await
        .unwrap();

    assert_eq!(task_info(&client, task.id).await.read_only, [photos]);
    assert_eq!(
        client.list_projects().await.unwrap()[0].read_only,
        Vec::<PathBuf>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_cannot_write_a_folder_its_project_keeps_read_only() {
    let harness = harness("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let project = client
        .create_project_reading("Album", vec![photos.clone()], vec![photos.clone()])
        .await
        .unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();

    let refused = client
        .set_folder_mode(
            FolderTarget::Task { id: task.id },
            &photos,
            FolderMode::ReadAndWrite,
        )
        .await
        .unwrap_err();

    assert!(
        refused_as(&refused, FailureKind::InvalidRequest),
        "{refused:?}"
    );
    assert!(
        format!("{refused:?}").contains("read only in the Project Album"),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_task_or_project_can_only_make_its_own_folders_read_only() {
    let harness = harness("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let elsewhere = directory(&harness, "Elsewhere");
    let project = client
        .create_project("Album", vec![photos.clone()])
        .await
        .unwrap();

    let reading = client
        .create_task_reading(
            None,
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Auto),
            Some(project.id),
            Vec::new(),
            vec![photos.clone()],
            None,
        )
        .await
        .unwrap();
    let task = client
        .create_task_reading(
            None,
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Auto),
            Some(project.id),
            Vec::new(),
            vec![elsewhere.clone()],
            None,
        )
        .await
        .unwrap_err();
    let other_project = client
        .create_project_reading("Notes", Vec::new(), vec![elsewhere])
        .await
        .unwrap_err();

    assert_eq!(reading.read_only, [photos]);
    for refused in [&task, &other_project] {
        assert!(
            refused_as(refused, FailureKind::InvalidRequest),
            "{refused:?}"
        );
        assert!(format!("{refused:?}").contains("Elsewhere"), "{refused:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn making_a_folder_read_only_while_claude_works_stops_the_turn_and_says_why() {
    let harness = harness(&format!("{HANDSHAKE}<\n{BEGIN}{OBEYS_THE_INTERRUPT}"));
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            vec![photos.clone()],
        )
        .await
        .unwrap();
    let mut subscription = start_turn(&client, task.id, "start").await;

    client
        .set_folder_mode(
            FolderTarget::Task { id: task.id },
            &photos,
            FolderMode::ReadOnly,
        )
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    assert_eq!(
        notices(&client, task.id).await,
        [(
            format!(
                "Claude stopped because {} became read only.",
                photos.display()
            ),
            Some(NoticeRemedy::Continue)
        )]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_folder_made_read_only_stops_its_working_tasks() {
    let harness = harness(&format!("{HANDSHAKE}<\n{BEGIN}{OBEYS_THE_INTERRUPT}"));
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let project = client
        .create_project("Album", vec![photos.clone()])
        .await
        .unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();
    let mut subscription = start_turn(&client, task.id, "start").await;

    client
        .set_folder_mode(
            FolderTarget::Project { id: project.id },
            &photos,
            FolderMode::ReadOnly,
        )
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    // The Project's change reaches the Task after the request is answered.
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Entry { entry } if matches!(entry.kind, EntryKind::Notice { .. }))
    })
    .await;
    assert_eq!(
        notices(&client, task.id).await,
        [(
            format!(
                "Claude stopped because {} became read only.",
                photos.display()
            ),
            Some(NoticeRemedy::Continue)
        )]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn making_a_folder_writable_while_claude_works_waits_for_the_turn() {
    let gate = Gate::new();
    let harness = harness(&format!("{HANDSHAKE}<\n{BEGIN}{}{END}", gate.wait()));
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    client
        .attach_folder_as(task.id, &photos, FolderMode::ReadOnly)
        .await
        .unwrap();
    let mut subscription = start_turn(&client, task.id, "start").await;

    client
        .set_folder_mode(
            FolderTarget::Task { id: task.id },
            &photos,
            FolderMode::ReadAndWrite,
        )
        .await
        .unwrap();

    updates_until(&mut subscription, |update| {
        matches!(update, Update::WaitingChanged { changes } if changes == &[WaitingChange::Writable])
    })
    .await;
    assert_eq!(
        task_info(&client, task.id).await.read_only,
        Vec::<PathBuf>::new()
    );
    gate.open();
    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    assert_eq!(harness.started().len(), 1, "claude wasn't stopped");
    assert_eq!(notices(&client, task.id).await, Vec::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automation_keeps_its_read_only_folders_and_its_runs_get_them() {
    let harness = harness(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let spec = AutomationSpec {
        name: "Album".to_owned(),
        prompt: "Sort the photos".to_owned(),
        project: None,
        folders: vec![photos.clone()],
        read_only: vec![photos.clone()],
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger: TriggerSpec::TerminalCommand,
        machines: None,
    };

    let automation = client.create_automation(spec).await.unwrap();
    let run = client
        .run_automation_now(automation.id)
        .await
        .unwrap()
        .started()
        .unwrap();

    assert_eq!(automation.spec.read_only, std::slice::from_ref(&photos));
    assert_eq!(
        client.list_automations().await.unwrap()[0].spec.read_only,
        std::slice::from_ref(&photos)
    );
    assert_eq!(task_info(&client, run.task).await.read_only, [photos]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automation_stays_editable_after_its_project_detaches_a_folder_it_kept_read_only() {
    let harness = harness(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let elsewhere = directory(&harness, "Elsewhere");
    let project = client
        .create_project("Album", vec![photos.clone()])
        .await
        .unwrap();
    let spec = AutomationSpec {
        name: "Album".to_owned(),
        prompt: "Sort the photos".to_owned(),
        project: Some(project.id),
        folders: Vec::new(),
        read_only: vec![photos.clone()],
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger: TriggerSpec::TerminalCommand,
        machines: None,
    };
    let automation = client.create_automation(spec).await.unwrap();
    client
        .detach_project_folder(project.id, photos.clone())
        .await
        .unwrap();

    let mut edited = client.list_automations().await.unwrap()[0].spec.clone();
    edited.name = "Albums".to_owned();
    let saved = client
        .update_automation(automation.id, edited.clone())
        .await
        .unwrap();
    edited.read_only.push(elsewhere);
    let refused = client
        .update_automation(automation.id, edited)
        .await
        .unwrap_err();

    assert_eq!(saved.spec.name, "Albums");
    assert_eq!(saved.spec.read_only, Vec::<PathBuf>::new());
    assert!(
        refused_as(&refused, FailureKind::InvalidRequest),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn attaching_a_folder_its_project_keeps_read_only_as_the_tasks_own_cannot_make_it_writable() {
    let harness = harness("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let project = client
        .create_project_reading("Album", vec![photos.clone()], vec![photos.clone()])
        .await
        .unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();

    let refused = client.attach_folder(task.id, &photos).await.unwrap_err();

    assert!(
        refused_as(&refused, FailureKind::InvalidRequest),
        "{refused:?}"
    );
    assert_eq!(
        task_info(&client, task.id).await.folders,
        Vec::<PathBuf>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn attaching_again_a_folder_the_project_keeps_read_only_cannot_make_it_writable() {
    let harness = harness("");
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let project = client
        .create_project_reading("Album", vec![photos.clone()], vec![photos.clone()])
        .await
        .unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap();
    client
        .attach_folder_as(task.id, &photos, FolderMode::ReadOnly)
        .await
        .unwrap();

    let refused = client.attach_folder(task.id, &photos).await.unwrap_err();

    assert!(
        refused_as(&refused, FailureKind::InvalidRequest),
        "{refused:?}"
    );
    assert_eq!(task_info(&client, task.id).await.read_only, [photos]);
}

#[tokio::test(flavor = "multi_thread")]
async fn attaching_a_project_folder_the_task_keeps_read_only_as_writable_waits_for_the_turn() {
    let gate = Gate::new();
    let harness = harness(&format!("{HANDSHAKE}<\n{BEGIN}{}{END}", gate.wait()));
    let client = harness.client().await;
    let photos = directory(&harness, "Photos");
    let project = client
        .create_project("Album", vec![photos.clone()])
        .await
        .unwrap();
    let task = client
        .create_task_reading(
            None,
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Auto),
            Some(project.id),
            Vec::new(),
            vec![photos.clone()],
            None,
        )
        .await
        .unwrap();
    let mut subscription = start_turn(&client, task.id, "start").await;

    client.attach_folder(task.id, &photos).await.unwrap();

    updates_until(&mut subscription, |update| {
        matches!(update, Update::WaitingChanged { changes } if changes == &[WaitingChange::Writable])
    })
    .await;
    let info = task_info(&client, task.id).await;
    assert_eq!(info.folders, std::slice::from_ref(&photos));
    assert_eq!(info.read_only, Vec::<PathBuf>::new());
    gate.open();
    updates_until(&mut subscription, turn_finished).await;
    assert_eq!(harness.started().len(), 1, "claude wasn't stopped");
}
