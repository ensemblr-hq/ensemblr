//! Read-only Folders across two Machines of one Account (ADR 0073, 0093):
//! a Folder one Machine makes read only for a Task stops a turn the other
//! runs in it at once, as a change made there would (ADR 0083).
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
use std::time::Duration;

use concierge_client::{EntryKind, FolderTarget, TurnOutcome, Update};
use concierge_core::{AccessLevel, ApprovalMode, FolderMode};
use support::server::{Server, open};
use support::{Fake, HANDSHAKE, Harness, PATIENCE, turn_finished, updates_until};
use tokio::time::{sleep, timeout};

const ADA: &str = "ada@example.com";

/// A turn that starts answering, then waits for an interrupt and obeys it.
const UNTIL_INTERRUPTED: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

/// A daemon whose `claude` plays `scenario`, with a stand-in sandbox.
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

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_another_machine_makes_read_only_for_a_task_stops_its_turn_here_at_once() {
    let server = Server::start(open()).await;
    let a = harness(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}"));
    let b = harness("");
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let photos = directory(&a, "Photos");
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            vec![photos.clone()],
        )
        .await
        .unwrap()
        .id;
    // The Task reaches the other Machine with its first message (ADR 0097).
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    timeout(PATIENCE, async {
        while !bc
            .list_tasks(false)
            .await
            .unwrap()
            .iter()
            .any(|info| info.id == task && info.folders.contains(&photos))
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();

    bc.set_folder_mode(
        FolderTarget::Task { id: task },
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
    // The notice may come before the turn's end or after it.
    let notice = format!(
        "Claude stopped because {} became read only.",
        photos.display()
    );
    timeout(PATIENCE, async {
        while !ac
            .history(task, None, 100)
            .await
            .unwrap()
            .entries
            .iter()
            .any(|entry| matches!(&entry.kind, EntryKind::Notice { text, .. } if *text == notice))
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_access_level_another_machine_lowers_stops_the_turn_here_at_once() {
    let server = Server::start(open()).await;
    let a = harness(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}"));
    let b = harness("");
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    timeout(PATIENCE, async {
        while !bc
            .list_tasks(false)
            .await
            .unwrap()
            .iter()
            .any(|info| info.id == task)
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();

    bc.set_access_level(task, AccessLevel::HomeAccess)
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
}

/// What another Machine narrows in a Task while a turn runs here.
enum Narrowing {
    MoveOutOfProject,
    ConnectorOff,
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_out_of_its_project_on_another_machine_stops_the_turn_here_at_once() {
    narrowed_elsewhere(Narrowing::MoveOutOfProject).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_another_machine_turns_off_stops_the_turn_here_at_once() {
    narrowed_elsewhere(Narrowing::ConnectorOff).await;
}

async fn narrowed_elsewhere(narrowing: Narrowing) {
    use concierge_core::ConnectorSetting;

    let server = Server::start(open()).await;
    let a = harness(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}"));
    let b = harness("");
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let project = ac.create_project("Shop", Vec::new()).await.unwrap();
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    // The `ensemblr` Connector is Off by default, so B's Off narrows only
    // from Allowed.
    if matches!(narrowing, Narrowing::ConnectorOff) {
        set_ensemblr(&ac, task, ConnectorSetting::Allowed).await;
    }
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    timeout(PATIENCE, async {
        while !bc
            .list_tasks(false)
            .await
            .unwrap()
            .iter()
            .any(|info| info.id == task && info.project == Some(project.id))
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();

    let notice = match narrowing {
        Narrowing::MoveOutOfProject => {
            bc.move_task(task, None).await.unwrap();
            "Claude stopped because the Task moved out of its Project."
        }
        Narrowing::ConnectorOff => {
            set_ensemblr(&bc, task, ConnectorSetting::Off).await;
            "Claude stopped because the Task's Connectors changed."
        }
    };

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    timeout(PATIENCE, async {
        while !ac
            .history(task, None, 100)
            .await
            .unwrap()
            .entries
            .iter()
            .any(|entry| matches!(&entry.kind, EntryKind::Notice { text, .. } if text == notice))
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
}

/// Sets the `ensemblr` Connector of `task` to `setting` from `client`.
async fn set_ensemblr(
    client: &concierge_client::Client,
    task: concierge_core::TaskId,
    setting: concierge_core::ConnectorSetting,
) {
    use concierge_client::{ConnectorChangeSpec, ConnectorScope};

    client
        .set_connectors(
            ConnectorScope::Task { task },
            false,
            vec![ConnectorChangeSpec {
                connector: Some("ensemblr".into()),
                setting: Some(setting),
            }],
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_another_machine_opens_up_lets_the_turn_here_finish() {
    use concierge_client::WaitingChange;
    use concierge_core::ConnectorSetting;

    let server = Server::start(open()).await;
    let a = harness(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}"));
    let b = harness("");
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    set_ensemblr(&ac, task, ConnectorSetting::Off).await;
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    timeout(PATIENCE, async {
        while !bc
            .list_tasks(false)
            .await
            .unwrap()
            .iter()
            .any(|info| info.id == task)
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();

    set_ensemblr(&bc, task, ConnectorSetting::Allowed).await;

    // Opening a Connector up waits for the turn, as it does when the
    // change is made here (ADR 0083).
    let updates = updates_until(&mut subscription, |update| {
        matches!(update, Update::WaitingChanged { changes } if changes == &[WaitingChange::Connectors])
    })
    .await;
    assert!(
        !updates.iter().any(turn_finished),
        "the turn went on: {updates:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_into_a_project_on_another_machine_waits_for_the_turn_here() {
    use concierge_client::WaitingChange;

    let server = Server::start(open()).await;
    let a = harness(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}"));
    let b = harness("");
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let project = ac.create_project("Shop", Vec::new()).await.unwrap();
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    timeout(PATIENCE, async {
        while !bc
            .list_tasks(false)
            .await
            .unwrap()
            .iter()
            .any(|info| info.id == task)
            || !bc
                .list_projects()
                .await
                .unwrap()
                .iter()
                .any(|info| info.id == project.id)
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();

    bc.move_task(task, Some(project.id)).await.unwrap();

    // A follow-up waits for the `claude` that runs in the Project, as it
    // does when the move is made here (ADR 0083).
    let updates = updates_until(&mut subscription, |update| {
        matches!(update, Update::WaitingChanged { changes } if changes == &[WaitingChange::Project { project: project.id }])
    })
    .await;
    assert!(
        !updates.iter().any(turn_finished),
        "the turn went on: {updates:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_another_machine_turns_off_starts_an_idle_claude_here_again() {
    use concierge_client::{ConnectorScope, NamedConnectorSetting, TaskListEvent};
    use concierge_core::ConnectorSetting;

    let server = Server::start(open()).await;
    // A `claude` kept for the next message answers it too, so only the
    // count of starts tells it was started again.
    let a = harness(&format!("{HANDSHAKE}{}{}", support::REPLY, support::REPLY));
    let b = harness("");
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    // From Allowed, so B's Off narrows (the default is Off).
    set_ensemblr(&ac, task, ConnectorSetting::Allowed).await;
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "first", Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await;
    timeout(PATIENCE, async {
        while !bc
            .list_tasks(false)
            .await
            .unwrap()
            .iter()
            .any(|info| info.id == task)
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();

    let mut list = ac.subscribe_task_list().await.unwrap();
    set_ensemblr(&bc, task, ConnectorSetting::Off).await;
    let off = NamedConnectorSetting {
        name: "ensemblr".into(),
        setting: ConnectorSetting::Off,
    };
    timeout(PATIENCE, async {
        while !ac
            .connectors(ConnectorScope::Task { task })
            .await
            .unwrap()
            .named
            .contains(&off)
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    // An open Connector report hears of it, as of a change made here.
    timeout(PATIENCE, async {
        while !matches!(list.next().await.unwrap(), TaskListEvent::ConnectorsChanged) {}
    })
    .await
    .expect("the Task list to hear the Connectors changed");
    // The store has the change a moment before the Task's actor does.
    sleep(Duration::from_millis(500)).await;

    ac.send_message(task, "second", Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(
        a.started().len(),
        2,
        "the second message started claude again"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn remote_task_link_removal_stops_the_turn_and_replaces_its_token() {
    remote_link_removal(false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn remote_project_link_removal_stops_the_turn_and_replaces_its_token() {
    remote_link_removal(true).await;
}

async fn remote_link_removal(project_links: bool) {
    use concierge_client::{ConnectorChangeSpec, ConnectorScope};
    use concierge_core::ConnectorSetting;
    use support::ensemblr::FakeEnsemblr;

    let server = Server::start(open()).await;
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.set_projects(&[("p-1", "Shop"), ("p-2", "Docs")]);
    let a = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{UNTIL_INTERRUPTED}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let b = harness("");
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let project = ac.create_project("Shop", Vec::new()).await.unwrap();
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    ac.set_connectors(
        ConnectorScope::Task { task },
        false,
        vec![ConnectorChangeSpec {
            connector: Some("ensemblr".into()),
            setting: Some(ConnectorSetting::Allowed),
        }],
    )
    .await
    .unwrap();
    let links = vec![linked("p-1", "Shop"), linked("p-2", "Docs")];
    if project_links {
        ac.set_project_ensemblr_projects(project.id, links)
            .await
            .unwrap();
    } else {
        ac.set_task_ensemblr_projects(task, links).await.unwrap();
    }
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    let old_token = a.ensemblr_tokens().last().unwrap().clone();
    wait_for_links(&bc, task, project.id, project_links).await;
    let remaining = vec![linked("p-2", "Docs")];
    if project_links {
        bc.set_project_ensemblr_projects(project.id, remaining)
            .await
            .unwrap();
    } else {
        bc.set_task_ensemblr_projects(task, remaining)
            .await
            .unwrap();
    }
    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    support::eventually(|| ensemblr.releases().contains(&old_token)).await;
    ac.send_message(task, "continue", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    assert_eq!(
        ensemblr.mint_scopes(),
        [
            vec!["p-1".to_owned(), "p-2".to_owned()],
            vec!["p-2".to_owned()]
        ]
    );
    assert_ne!(a.ensemblr_tokens().last().unwrap(), &old_token);
}
/// Returns an Ensemblr Project fixture for the supplied identifiers.
fn linked(id: &str, name: &str) -> concierge_client::EnsemblrProjectInfo {
    concierge_client::EnsemblrProjectInfo {
        origin: None,
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

async fn wait_for_links(
    client: &concierge_client::Client,
    task: concierge_core::TaskId,
    project: concierge_core::ProjectId,
    project_links: bool,
) {
    timeout(PATIENCE, async {
        loop {
            let tasks = client.list_tasks(false).await.unwrap();
            let projects = client.list_projects().await.unwrap();
            if tasks
                .iter()
                .any(|info| info.id == task && (project_links || info.ensemblr_projects.len() == 2))
                && projects.iter().any(|info| {
                    info.id == project && (!project_links || info.ensemblr_projects.len() == 2)
                })
            {
                break;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
}
