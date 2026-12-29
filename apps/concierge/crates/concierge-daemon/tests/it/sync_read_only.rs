//! Read-only Folders across two Machines of one Account (ADR 0073, 0093):
//! a Folder one Machine makes read only for a Task stops a turn the other
//! runs in it at once, as a change made there would (ADR 0083).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support;
use std::time::Duration;

use crate::support::ensemblr::FakeEnsemblr;
use crate::support::server::{Server, open};
use crate::support::{
    Fake, HANDSHAKE, Harness, PATIENCE, UNTIL_INTERRUPTED, directory, linked, listed_with,
    turn_finished, until, updates_until,
};
use concierge_client::{Client, EntryKind, FolderTarget, TurnOutcome, Update};
use concierge_core::{AccessLevel, ApprovalMode, FolderMode, TaskId};
use tokio::time::{sleep, timeout};

const ADA: &str = "ada@example.com";

/// A server, and two sandboxed Machines signed in to one Account on it,
/// with their clients: the first plays `scenario`.
async fn signed_pair(scenario: &str) -> (Server, Harness, Harness, Client, Client) {
    let server = Server::start(open()).await;
    let a = Harness::sandboxed(scenario);
    let b = Harness::sandboxed("");
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    (server, a, b, ac, bc)
}

/// Waits until `task`'s history, as `client` reads it, has the Notice
/// `text`.
async fn until_noticed(client: &Client, task: TaskId, text: &str) {
    timeout(PATIENCE, async {
        while !client
            .history(task, None, 100)
            .await
            .unwrap()
            .entries
            .iter()
            .any(
                |entry| matches!(&entry.kind, EntryKind::Notice { text: said, .. } if said == text),
            )
        {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
}

/// The Task reaches the other Machine with its first message (ADR 0097). The
/// notice may come before the turn's end or after it.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_another_machine_makes_read_only_for_a_task_stops_its_turn_here_at_once() {
    let (_server, a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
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
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    listed_with(&bc, task, |info| info.folders.contains(&photos)).await;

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
    let notice = format!(
        "Claude stopped because {} became read only.",
        photos.display()
    );
    until_noticed(&ac, task, &notice).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_access_level_another_machine_lowers_stops_the_turn_here_at_once() {
    let (_server, _a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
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
    listed_with(&bc, task, |_| true).await;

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
async fn a_folder_another_machine_detaches_from_a_task_stops_its_turn_here_at_once() {
    detached_elsewhere(Attached::ToTheTask).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_another_machine_detaches_from_a_project_stops_its_tasks_turn_here_at_once() {
    detached_elsewhere(Attached::ToItsProject).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn detaching_the_tasks_copy_then_its_projects_elsewhere_stops_the_turn_here() {
    detached_in_two_batches(Attached::ToTheTask).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn detaching_the_projects_copy_then_the_tasks_elsewhere_stops_the_turn_here() {
    detached_in_two_batches(Attached::ToItsProject).await;
}

/// A Task on Machine A has one Folder twice, its own and its Project's.
/// Machine B detaches the copy `first` names, A takes that in, and B detaches
/// the other: only that second batch takes anything away, and A's turn stops.
async fn detached_in_two_batches(first: Attached) {
    let (_server, a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
    let photos = directory(&a, "Photos");
    let project = ac
        .create_project("Album", vec![photos.clone()])
        .await
        .unwrap()
        .id;
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project),
            vec![photos.clone()],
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
    listed_with(&bc, task, |info| info.folders.contains(&photos)).await;
    until("the Project's Folder", || async {
        let projects = bc.list_projects().await.unwrap();
        projects
            .iter()
            .any(|info| info.id == project && info.folders.contains(&photos))
            .then_some(())
    })
    .await;

    match first {
        Attached::ToTheTask => {
            bc.detach_folder(task, &photos).await.unwrap();
            listed_with(&ac, task, |info| !info.folders.contains(&photos)).await;
            bc.detach_project_folder(project, &photos).await.unwrap();
        }
        Attached::ToItsProject => {
            bc.detach_project_folder(project, &photos).await.unwrap();
            until("the Project without its Folder", || async {
                let projects = ac.list_projects().await.unwrap();
                projects
                    .iter()
                    .any(|info| info.id == project && info.folders.is_empty())
                    .then_some(())
            })
            .await;
            bc.detach_folder(task, &photos).await.unwrap();
        }
    }

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    let notice = format!("Claude stopped because {} was detached.", photos.display());
    until_noticed(&ac, task, &notice).await;
}

/// Machine B detaches a Folder that another one covers, then the covering
/// one, so only the place A's agent was given is left to judge by.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_another_machine_detaches_from_under_and_around_stops_the_turn_here() {
    let (_server, a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
    let photos = directory(&a, "Photos");
    let raw = directory(&a, "Photos/raw");
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            vec![raw.clone()],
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
    ac.attach_folder(task, &photos).await.unwrap();
    listed_with(&bc, task, |info| {
        info.folders.contains(&photos) && info.folders.contains(&raw)
    })
    .await;

    bc.detach_folder(task, &raw).await.unwrap();
    listed_with(&ac, task, |info| !info.folders.contains(&raw)).await;
    bc.detach_folder(task, &photos).await.unwrap();

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    let notice = format!("Claude stopped because {} was detached.", raw.display());
    until_noticed(&ac, task, &notice).await;
}

/// Taking a Folder off this Machine waits for the next message, so another
/// Machine's change that detaches nothing doesn't stop the turn for it
/// (ADR 0297).
#[tokio::test(flavor = "multi_thread")]
async fn a_change_elsewhere_that_detaches_nothing_leaves_a_mapped_away_folders_turn() {
    use concierge_client::WaitingChange;
    let (_server, a, b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
    let camera = directory(&a, "Camera");
    let elsewhere = directory(&a, "Elsewhere");
    let task = ac
        .create_task_at(
            AccessLevel::HomeAccess,
            ApprovalMode::Auto,
            None,
            vec![camera.clone()],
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
    listed_with(&bc, task, |info| info.folders.contains(&camera)).await;
    ac.map_folder(FolderTarget::Task { id: task }, &camera, Some(elsewhere))
        .await
        .unwrap();

    bc.attach_folder(task, &directory(&b, "Receipts"))
        .await
        .unwrap();
    bc.set_access_level(task, AccessLevel::FullAccess)
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, |update| {
        matches!(update, Update::WaitingChanged { .. }) || turn_finished(update)
    })
    .await;
    assert!(matches!(
        updates.last(),
        Some(Update::WaitingChanged { changes })
            if changes == &[WaitingChange::AccessLevel { level: AccessLevel::FullAccess }]
    ));
}

/// Machine B detaches the Project's Folder and attaches it again before A
/// hears of either, so one batch holds both. The detach forgot A's place for
/// it (ADR 0076), so A's turn stops.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_another_machine_detaches_and_attaches_again_at_once_stops_the_turn_here() {
    let (server, a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
    let photos = directory(&a, "Photos");
    let mut attached = attached_again(server, &ac, &bc, &photos, Vec::new()).await;

    let updates = updates_until(&mut attached.subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    let notice = format!("Claude stopped because {} was detached.", photos.display());
    until_noticed(&ac, attached.task, &notice).await;
}

/// As above, but the Task on A has the directory around the Folder as its own,
/// so the same batch takes nothing away. A later change shows the batch was
/// taken in.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_detached_and_attached_again_elsewhere_leaves_a_turn_that_still_has_it() {
    use concierge_client::WaitingChange;
    use concierge_core::ConnectorSetting;
    let (server, a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
    let own = vec![directory(&a, "Pictures")];
    let photos = directory(&a, "Pictures/Photos");
    let mut attached = attached_again(server, &ac, &bc, &photos, own).await;
    until("the batch with the new name", || async {
        let projects = ac.list_projects().await.unwrap();
        projects
            .iter()
            .any(|info| info.name == "Albums")
            .then_some(())
    })
    .await;

    set_ensemblr(&bc, attached.task, ConnectorSetting::Allowed).await;

    let updates = updates_until(&mut attached.subscription, |update| {
        matches!(update, Update::WaitingChanged { .. }) || turn_finished(update)
    })
    .await;
    assert!(
        matches!(
            updates.last(),
            Some(Update::WaitingChanged { changes }) if changes == &[WaitingChange::Connectors]
        ),
        "the turn went on: {updates:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_folder_attached_again_elsewhere_leaves_a_task_with_its_own_copy() {
    use concierge_client::WaitingChange;
    use concierge_core::ConnectorSetting;
    let (server, a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
    let photos = directory(&a, "Photos");
    let mut attached = attached_again(server, &ac, &bc, &photos, vec![photos.clone()]).await;
    until("the batch with the new name", || async {
        let projects = ac.list_projects().await.unwrap();
        projects
            .iter()
            .any(|info| info.name == "Albums")
            .then_some(())
    })
    .await;

    set_ensemblr(&bc, attached.task, ConnectorSetting::Allowed).await;

    let updates = updates_until(&mut attached.subscription, |update| {
        matches!(update, Update::WaitingChanged { .. }) || turn_finished(update)
    })
    .await;
    assert!(
        matches!(
            updates.last(),
            Some(Update::WaitingChanged { changes }) if changes == &[WaitingChange::Connectors]
        ),
        "the turn went on: {updates:?}"
    );
    let tasks = ac.list_tasks(false).await.unwrap();
    let task = tasks.iter().find(|info| info.id == attached.task).unwrap();
    assert!(
        task.places
            .iter()
            .any(|place| place.here.as_deref() == Some(photos.as_path())),
        "{:?}",
        task.places
    );
}

/// A Task whose turn runs on Machine A, after B's changes reached the server.
struct AttachedAgain {
    task: TaskId,
    subscription: concierge_client::TaskSubscription,
    _server: Server,
}

/// Starts a turn on A in a Task of a Project with the Folder `photos`, the
/// Task's `own` Folders beside it, then has B detach and attach `photos` again
/// and rename the Project while the server is down, so A takes all three in
/// together.
async fn attached_again(
    mut server: Server,
    ac: &Client,
    bc: &Client,
    photos: &std::path::Path,
    own: Vec<std::path::PathBuf>,
) -> AttachedAgain {
    let project = ac
        .create_project("Album", vec![photos.to_path_buf()])
        .await
        .unwrap()
        .id;
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project),
            own,
        )
        .await
        .unwrap()
        .id;
    set_ensemblr(ac, task, concierge_core::ConnectorSetting::Off).await;
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    listed_with(bc, task, |info| info.project == Some(project)).await;
    until("the Project's Folder", || async {
        let projects = bc.list_projects().await.unwrap();
        projects
            .iter()
            .any(|info| info.id == project && !info.folders.is_empty())
            .then_some(())
    })
    .await;

    server.stop().await;
    bc.detach_project_folder(project, photos).await.unwrap();
    bc.attach_project_folder(project, photos).await.unwrap();
    bc.rename_project(project, "Albums").await.unwrap();
    server.restart().await;
    AttachedAgain {
        task,
        subscription,
        _server: server,
    }
}

/// Where the Folder that another Machine detaches is attached.
#[derive(Clone, Copy)]
enum Attached {
    ToTheTask,
    ToItsProject,
}

/// Detaches a Folder on Machine B while Machine A works on a Task that has
/// it through `attached`, and checks that A's turn stops.
async fn detached_elsewhere(attached: Attached) {
    let (_server, a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
    let photos = directory(&a, "Photos");
    let project = match attached {
        Attached::ToTheTask => None,
        Attached::ToItsProject => Some(
            ac.create_project("Album", vec![photos.clone()])
                .await
                .unwrap()
                .id,
        ),
    };
    let own = match attached {
        Attached::ToTheTask => vec![photos.clone()],
        Attached::ToItsProject => Vec::new(),
    };
    let task = ac
        .create_task_at(AccessLevel::FullAccess, ApprovalMode::Auto, project, own)
        .await
        .unwrap()
        .id;
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    match project {
        None => {
            listed_with(&bc, task, |info| info.folders.contains(&photos)).await;
            bc.detach_folder(task, &photos).await.unwrap();
        }
        Some(project) => {
            listed_with(&bc, task, |info| info.project == Some(project)).await;
            until("the Project's Folder", || async {
                let projects = bc.list_projects().await.unwrap();
                projects
                    .iter()
                    .any(|info| info.id == project && info.folders.contains(&photos))
                    .then_some(())
            })
            .await;
            bc.detach_project_folder(project, &photos).await.unwrap();
        }
    }

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    let notice = format!("Claude stopped because {} was detached.", photos.display());
    until_noticed(&ac, task, &notice).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_out_of_its_project_on_another_machine_stops_the_turn_here_at_once() {
    narrowed_elsewhere(Narrowing::MoveOutOfProject).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_another_machine_turns_off_stops_the_turn_here_at_once() {
    narrowed_elsewhere(Narrowing::ConnectorOff).await;
}

/// Makes the `narrowing` on Machine B while Machine A works on the Task, and
/// checks that A's turn stops.
///
/// The `ensemblr` Connector is Off by default, so B's Off narrows only from
/// Allowed.
async fn narrowed_elsewhere(narrowing: Narrowing) {
    use concierge_core::ConnectorSetting;

    let (_server, _a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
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
    if matches!(narrowing, Narrowing::ConnectorOff) {
        set_ensemblr(&ac, task, ConnectorSetting::Allowed).await;
    }
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "start", Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    listed_with(&bc, task, |info| info.project == Some(project.id)).await;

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
    until_noticed(&ac, task, notice).await;
}

/// Sets the `ensemblr` Connector of `task` to `setting` from `client`.
async fn set_ensemblr(client: &Client, task: TaskId, setting: concierge_core::ConnectorSetting) {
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

/// Opening a Connector up waits for the turn, as it does when the change is
/// made here (ADR 0083).
#[tokio::test(flavor = "multi_thread")]
async fn a_connector_another_machine_opens_up_lets_the_turn_here_finish() {
    use concierge_client::WaitingChange;
    use concierge_core::ConnectorSetting;

    let (_server, _a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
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
    listed_with(&bc, task, |_| true).await;

    set_ensemblr(&bc, task, ConnectorSetting::Allowed).await;

    let updates = updates_until(&mut subscription, |update| {
        matches!(update, Update::WaitingChanged { changes } if changes == &[WaitingChange::Connectors])
    })
    .await;
    assert!(
        !updates.iter().any(turn_finished),
        "the turn went on: {updates:?}"
    );
}

/// A follow-up waits for the `claude` that runs in the Project, as it does
/// when the move is made here (ADR 0083).
#[tokio::test(flavor = "multi_thread")]
async fn a_move_into_a_project_on_another_machine_waits_for_the_turn_here() {
    use concierge_client::WaitingChange;

    let (_server, _a, _b, ac, bc) = signed_pair(&format!("{HANDSHAKE}{UNTIL_INTERRUPTED}")).await;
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

    let updates = updates_until(&mut subscription, |update| {
        matches!(update, Update::WaitingChanged { changes } if changes == &[WaitingChange::Project { project: project.id }])
    })
    .await;
    assert!(
        !updates.iter().any(turn_finished),
        "the turn went on: {updates:?}"
    );
}

/// A `claude` kept for the next message answers it too, so only the count of
/// starts tells it was started again. From Allowed, so B's Off narrows (the
/// default is Off). An open Connector report hears of it, as of a change made
/// here. The store has the change a moment before the Task's actor does.
#[tokio::test(flavor = "multi_thread")]
async fn a_connector_another_machine_turns_off_starts_an_idle_claude_here_again() {
    use concierge_client::{ConnectorScope, NamedConnectorSetting, TaskListEvent};
    use concierge_core::ConnectorSetting;

    let server = Server::start(open()).await;
    let a = Harness::sandboxed(&format!("{HANDSHAKE}{}{}", support::REPLY, support::REPLY));
    let b = Harness::sandboxed("");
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
    set_ensemblr(&ac, task, ConnectorSetting::Allowed).await;
    let mut subscription = ac.subscribe_task(task).await.unwrap();
    ac.send_message(task, "first", Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await;
    listed_with(&bc, task, |_| true).await;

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
    timeout(PATIENCE, async {
        while !matches!(list.next().await.unwrap(), TaskListEvent::ConnectorsChanged) {}
    })
    .await
    .expect("the Task list to hear the Connectors changed");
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

/// Removes an Ensemblr Project link on Machine B while Machine A works on the
/// Task, a Project's link when `project_links` and the Task's own otherwise,
/// and checks that A's turn stops and its token is replaced.
async fn remote_link_removal(project_links: bool) {
    use concierge_client::{ConnectorChangeSpec, ConnectorScope};
    use concierge_core::ConnectorSetting;

    let server = Server::start(open()).await;
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.set_projects(&[("p-1", "Shop"), ("p-2", "Docs")]);
    let a = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{UNTIL_INTERRUPTED}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let b = Harness::sandboxed("");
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

/// Waits until `client` lists `task` and `project` with both links on the
/// Project when `project_links`, else on the Task.
async fn wait_for_links(
    client: &Client,
    task: TaskId,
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

/// Two signed-in Machines and a Task on A that reaches `p-1` through its
/// Project's link, with the Connector on and A's `claude` playing `scenario`.
struct LinkedByProject {
    ensemblr: FakeEnsemblr,
    a: Harness,
    ac: Client,
    bc: Client,
    task: TaskId,
    project: concierge_core::ProjectId,
    _server: Server,
    _b: Harness,
}

/// Sets [`LinkedByProject`] up.
async fn linked_by_project(scenario: &str) -> LinkedByProject {
    let server = Server::start(open()).await;
    let ensemblr = FakeEnsemblr::start().await;
    let a = Harness::with(&Fake {
        scenario,
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let b = Harness::sandboxed("");
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, ADA).await;
    let project = ac.create_project("Shop", Vec::new()).await.unwrap().id;
    ac.set_project_ensemblr_projects(project, vec![linked("p-1", "Shop")])
        .await
        .unwrap();
    let task = ac
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project),
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    set_ensemblr(&ac, task, concierge_core::ConnectorSetting::Allowed).await;
    LinkedByProject {
        ensemblr,
        a,
        ac,
        bc,
        task,
        project,
        _server: server,
        _b: b,
    }
}

impl LinkedByProject {
    /// Waits until B lists the Task in its Project.
    async fn listed_on_b(&self) {
        listed_with(&self.bc, self.task, |info| {
            info.project == Some(self.project)
        })
        .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn remote_move_releases_idle_token_before_next_send() {
    let linked = linked_by_project(&format!("{HANDSHAKE}{0}{0}", support::REPLY)).await;
    let mut subscription = linked.ac.subscribe_task(linked.task).await.unwrap();
    linked
        .ac
        .send_message(linked.task, "start", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    linked.listed_on_b().await;
    let token = linked.a.ensemblr_tokens().last().unwrap().clone();

    linked.bc.move_task(linked.task, None).await.unwrap();

    support::eventually(|| linked.ensemblr.releases().contains(&token)).await;
    let history = linked.ac.history(linked.task, None, 100).await.unwrap();
    assert!(
        !history.entries.iter().any(
            |entry| matches!(&entry.kind, EntryKind::Notice { text, .. } if text.contains("stopped"))
        ),
        "an idle move interrupts nothing"
    );
    linked
        .ac
        .send_message(linked.task, "again", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    assert_eq!(linked.ensemblr.mint_scopes(), [["p-1".to_owned()]]);
    assert_eq!(linked.a.ensemblr_tokens().last().unwrap(), "unset");
}

#[tokio::test(flavor = "multi_thread")]
async fn move_during_launch_replaces_old_scope() {
    let linked = linked_by_project(&format!("{HANDSHAKE}{}", support::REPLY)).await;
    linked.ensemblr.hold_mints(true);
    let mut subscription = linked.ac.subscribe_task(linked.task).await.unwrap();
    linked
        .ac
        .send_message(linked.task, "start", Vec::new())
        .await
        .unwrap();
    support::eventually(|| linked.ensemblr.mint_scopes().len() == 1).await;
    linked.listed_on_b().await;

    linked.bc.move_task(linked.task, None).await.unwrap();

    updates_until(&mut subscription, turn_finished).await;
    linked.ensemblr.hold_mints(false);
    assert_eq!(linked.a.ensemblr_tokens(), ["unset"]);
}
