//! Linked Ensemblr Projects through the Bridge: a Task's token reaches its
//! Project's links and its own, a Task that reaches none gets no server, a
//! change reaches a running Task, Ensemblr's Projects are listed while it
//! runs, and an agent's message goes to the Task whose orchestrator wrote
//! it.

use concierge_client::{
    Client, EntryKind, FailureKind, NoticeRemedy, TaskListEvent, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use concierge_protocol::EnsemblrState;
use tokio::time::timeout;

use super::{ClientError, bridge_state, connector_on, enable, linked, message_from, say};
use crate::support::ensemblr::{FakeEnsemblr, PROJECT};
use crate::support::{
    Fake, HANDSHAKE, Harness, OBEYS_THE_INTERRUPT, PATIENCE, REPLY, eventually, turn_finished,
    updates_until,
};

/// What starts a turn: Claude Code's `init`, then the first of the answer.
pub(super) const BEGIN: &str = r#"> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#;

/// A daemon reaching `ensemblr`, whose `claude` answers `replies` messages
/// each time it starts.
fn harness(ensemblr: &FakeEnsemblr, replies: usize) -> Harness {
    Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{}", REPLY.repeat(replies)),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    })
}

fn scope(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_mints_with_its_projects_links_first_then_its_own() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.set_projects(&[PROJECT, ("p-2", "Docs")]);
    let harness = harness(&ensemblr, 1);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let project = client.create_project("Shop", Vec::new()).await.unwrap();
    client
        .set_project_ensemblr_projects(project.id, vec![linked("p-2", "Docs")])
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
        .unwrap()
        .id;
    enable(&client, task).await;

    say(&client, task, "hello").await;

    assert_eq!(ensemblr.mint_scopes(), [scope(&["p-2", "p-1"])]);
    assert_ne!(harness.ensemblr_tokens().last().unwrap(), "unset");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_links_none_ensemblr_knows_gets_no_server() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = harness(&ensemblr, 1);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let unlinked = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    connector_on(&client, unlinked).await;
    let unknown = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    connector_on(&client, unknown).await;
    client
        .set_task_ensemblr_projects(unknown, vec![linked("gone", "Gone")])
        .await
        .unwrap();

    say(&client, unlinked, "hello").await;
    say(&client, unknown, "hello").await;

    assert_eq!(ensemblr.mint_scopes(), [scope(&["gone"])]);
    assert_eq!(harness.ensemblr_tokens(), ["unset", "unset"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_change_reaches_the_task_before_its_next_message() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.set_projects(&[PROJECT, ("p-2", "Docs")]);
    let harness = harness(&ensemblr, 1);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    enable(&client, task).await;
    say(&client, task, "hello").await;

    client
        .set_task_ensemblr_projects(task, vec![linked("p-1", "Shop"), linked("p-2", "Docs")])
        .await
        .unwrap();
    say(&client, task, "hello").await;
    client
        .set_task_ensemblr_projects(task, Vec::new())
        .await
        .unwrap();
    say(&client, task, "hello").await;

    assert_eq!(
        ensemblr.mint_scopes(),
        [scope(&["p-1"]), scope(&["p-1", "p-2"])]
    );
    assert_eq!(harness.ensemblr_tokens().last().unwrap(), "unset");
}

#[tokio::test(flavor = "multi_thread")]
async fn ensemblrs_projects_are_listed_while_it_runs_and_refused_otherwise() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = harness(&ensemblr, 0);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;

    let listed = client.ensemblr_projects().await.unwrap();
    ensemblr.remove_file();
    bridge_state(&client, EnsemblrState::NotRunning).await;
    let refused = client.ensemblr_projects().await.unwrap_err();

    assert_eq!(listed, [linked(PROJECT.0, PROJECT.1)]);
    assert!(
        matches!(&refused, ClientError::Daemon(failure)
            if failure.kind == FailureKind::EnsemblrUnavailable),
        "{refused}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agents_message_goes_to_the_task_whose_orchestrator_wrote_it() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = harness(&ensemblr, 2);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let bridge = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    let origin = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    connector_on(&client, bridge).await;
    client.set_ensemblr_task(Some(bridge)).await.unwrap();
    let nowhere = "00000000-0000-0000-0000-0000000000ff".to_owned();

    ensemblr.push(message_from(
        "m1",
        "From the origin",
        Some(origin.to_string()),
    ));
    ensemblr.push(message_from("m2", "From an unknown Task", Some(nowhere)));
    ensemblr.push(message_from("m3", "From no Task", None));
    eventually(|| {
        let acks = ensemblr.acks();
        ["m1", "m2", "m3"]
            .iter()
            .all(|id| acks.iter().any(|ack| ack.id == *id && ack.delivered))
    })
    .await;

    said(&client, origin, "From the origin").await;
    said(&client, bridge, "From an unknown Task").await;
    said(&client, bridge, "From no Task").await;
    assert!(!history_has(&client, bridge, "From the origin").await);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_orchestrators_report_reaches_its_task_with_no_bridge_task_picked() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = harness(&ensemblr, 1);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let origin = client.create_task(ApprovalMode::Auto).await.unwrap().id;

    ensemblr.push(message_from("m1", "Done", Some(origin.to_string())));
    ensemblr.push(message_from("m2", "From no Task", None));
    said(&client, origin, "Done").await;
    eventually(|| {
        let acks = ensemblr.acks();
        acks.iter().any(|ack| ack.id == "m1" && ack.delivered)
            && acks
                .iter()
                .any(|ack| ack.id == "m2" && !ack.delivered && ack.reason.is_some())
    })
    .await;
}

/// Waits until `task`'s history holds a message ending in `text`.
async fn said(client: &Client, task: TaskId, text: &str) {
    timeout(PATIENCE, async {
        while !history_has(client, task, text).await {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{task} never got {text:?}"));
}

async fn history_has(client: &Client, task: TaskId, text: &str) -> bool {
    let (history, _) = client.attach(task).await.unwrap();
    history.iter().any(|entry| {
        matches!(&entry.kind, EntryKind::Message { text: said, .. } if said.ends_with(text))
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_link_taken_away_stops_its_working_tasks_and_says_why() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}<\n{BEGIN}{OBEYS_THE_INTERRUPT}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let project = client.create_project("Shop", Vec::new()).await.unwrap();
    client
        .set_project_ensemblr_projects(project.id, vec![linked(PROJECT.0, PROJECT.1)])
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
        .unwrap()
        .id;
    connector_on(&client, task).await;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "start", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;

    client
        .set_project_ensemblr_projects(project.id, Vec::new())
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Entry { entry } if matches!(entry.kind, EntryKind::Notice { .. }))
    })
    .await;
    let (history, _) = client.attach(task).await.unwrap();
    assert!(history.iter().any(|entry| matches!(
        &entry.kind,
        EntryKind::Notice { text, remedy: Some(NoticeRemedy::Continue), cause: None }
            if text == "Claude stopped because the Task's linked Ensemblr Projects changed."
    )));
    assert_eq!(ensemblr.mint_scopes(), [scope(&["p-1"])]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_its_full_task_refuses_is_not_delivered_and_goes_to_no_other_task() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}<\n{BEGIN}<\n"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let bridge = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    let origin = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    connector_on(&client, bridge).await;
    client.set_ensemblr_task(Some(bridge)).await.unwrap();
    let mut subscription = client.subscribe_task(origin).await.unwrap();
    client
        .send_message(origin, "work", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;

    for n in 0..=100 {
        ensemblr.push(message_from(
            &format!("m{n}"),
            &format!("Report {n}"),
            Some(origin.to_string()),
        ));
    }
    eventually(|| {
        let acks = ensemblr.acks();
        (0..100).all(|n| {
            acks.iter()
                .any(|ack| ack.id == format!("m{n}") && ack.delivered)
        }) && acks
            .iter()
            .any(|ack| ack.id == "m100" && !ack.delivered && ack.reason.is_some())
    })
    .await;

    assert!(!history_has(&client, bridge, "Report 100").await);
}

/// A link from another Machine must mint the local clone's id.
#[tokio::test(flavor = "multi_thread")]
async fn a_remote_link_mints_the_local_clone() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.set_projects(&[("b", "Website")]);
    ensemblr.set_origin("github.com/owner/repo");
    let harness = harness(&ensemblr, 1);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    connector_on(&client, task).await;
    let link = concierge_client::EnsemblrProjectInfo {
        origin: Some("github.com/owner/repo".to_owned()),
        ..linked("a", "Website")
    };
    client
        .set_task_ensemblr_projects(task, vec![link])
        .await
        .unwrap();
    say(&client, task, "hello").await;
    assert_eq!(ensemblr.mint_scopes(), [scope(&["b"])]);
    assert_ne!(harness.ensemblr_tokens().last().unwrap(), "unset");
}

#[tokio::test(flavor = "multi_thread")]
async fn failed_mint_retries_once_on_next_turn() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.refuse_mints(1);
    let harness = harness(&ensemblr, 2);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    enable(&client, task).await;

    say(&client, task, "first").await;
    assert_eq!(harness.ensemblr_tokens(), ["unset"]);
    let prompt = harness.system_prompt();
    assert!(
        prompt.contains("can't reach these Linked Ensemblr Projects right now — \"Shop\"."),
        "{prompt}"
    );

    say(&client, task, "second").await;
    say(&client, task, "third").await;

    assert_eq!(ensemblr.mint_scopes(), [scope(&["p-1"]), scope(&["p-1"])]);
    assert_eq!(
        harness.started().len(),
        2,
        "only the failed start is replaced"
    );
    assert_ne!(harness.ensemblr_tokens().last().unwrap(), "unset");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_is_told_which_of_its_links_the_token_does_not_reach() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = harness(&ensemblr, 1);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    connector_on(&client, task).await;
    client
        .set_task_ensemblr_projects(
            task,
            vec![linked(PROJECT.0, PROJECT.1), linked("p-9", "Gone")],
        )
        .await
        .unwrap();

    say(&client, task, "first").await;

    assert_eq!(ensemblr.mint_scopes(), [scope(&["p-1", "p-9"])]);
    assert_ne!(harness.ensemblr_tokens().last().unwrap(), "unset");
    let prompt = harness.system_prompt();
    assert!(
        prompt.contains("can't reach these Linked Ensemblr Projects right now — \"Gone\"."),
        "{prompt}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn offline_and_off_do_not_spin() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.remove_file();
    let harness = harness(&ensemblr, 4);
    let client = harness.client().await;
    let offline = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    enable(&client, offline).await;

    say(&client, offline, "first").await;
    say(&client, offline, "second").await;

    assert_eq!(harness.started().len(), 1);
    let off = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    client
        .set_task_ensemblr_projects(off, vec![linked("p-1", "Shop")])
        .await
        .unwrap();
    say(&client, off, "first").await;
    say(&client, off, "second").await;

    assert_eq!(harness.started().len(), 2, "one start for each Task");
    assert_eq!(ensemblr.mint_scopes(), [] as [Vec<String>; 0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_a_task_tells_open_connector_reports() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = harness(&ensemblr, 1);
    let client = harness.client().await;
    let project = client.create_project("Shop", Vec::new()).await.unwrap();
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    let mut list = client.subscribe_task_list().await.unwrap();

    client.move_task(task, Some(project.id)).await.unwrap();

    timeout(PATIENCE, async {
        while !matches!(list.next().await.unwrap(), TaskListEvent::ConnectorsChanged) {}
    })
    .await
    .expect("open Connector reports to hear of the move");
}
