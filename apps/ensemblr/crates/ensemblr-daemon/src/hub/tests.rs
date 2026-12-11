//! The hub: merging, full queues, followers, the Activity it folds, the
//! quiet throttle and the Harnesses.

use std::path::PathBuf;

use ensemblr_core::settings::RepoSettings;
use ensemblr_core::{
    BoardColumn, BranchName, Lifecycle, NameState, Ownership, ProjectId, Source, WorkspaceId,
    WorkspaceName,
};
use ensemblr_protocol::{
    ChangeTotals, FileChange, FileStatus, RequestId, ServerFrame, SetupState, Update, WatchState,
    WorkState, WorkspaceDetail, WorkspaceSummary,
};
use tokio::sync::mpsc;

use super::Hub;
use crate::outbox::{ConnectionId, Outbox, Subscriber};

mod summaries;

pub(crate) fn workspace_id(n: u8) -> WorkspaceId {
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
        .parse()
        .unwrap()
}

fn project_id() -> ProjectId {
    "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5e00".parse().unwrap()
}

/// A live Workspace as the lifecycle would put it.
pub(crate) fn detail(id: WorkspaceId, name: &str) -> WorkspaceDetail {
    WorkspaceDetail {
        summary: WorkspaceSummary {
            id,
            project: project_id(),
            name: WorkspaceName::new(name).unwrap(),
            naming: NameState::default(),
            branch: BranchName::new(name).unwrap(),
            ownership: Ownership::Cut,
            base: None,
            column: BoardColumn::InProgress,
            rank: String::new(),
            pinned: false,
            locked: false,
            lifecycle: Lifecycle::Live,
            state: WorkState::Ready,
            setup: SetupState::NotConfigured,
            changes: None,
            permission_mode: ensemblr_core::PermissionMode::WorkspaceTrusted,
            activity: ensemblr_core::activity::Activity::default(),
            pr: None,
            pr_number: None,
            moved_to: None,
            children: Vec::new(),
            asked_from_another_machine: false,
            running: Vec::new(),
            linear_issue: None,
        },
        path: PathBuf::from("/nowhere").join(name),
        port: 41_000,
        source: Source::DefaultBranch,
        settings: RepoSettings::default(),
        settings_diagnostics: Vec::new(),
        files: Vec::new(),
        watch: WatchState::Closed,
        dock: ensemblr_protocol::Dock::default(),
    }
}

/// A subscriber whose connection queues `room` frames.
pub(crate) fn subscriber(
    connection: u64,
    subscription: u64,
    room: usize,
) -> (Subscriber, mpsc::Receiver<ServerFrame>) {
    let (frames, received) = mpsc::channel(room);
    let outbox = Outbox::new(ConnectionId(connection), frames);
    (Subscriber::new(RequestId(subscription), outbox), received)
}

pub(crate) fn updates(received: &mut mpsc::Receiver<ServerFrame>) -> Vec<Update> {
    std::iter::from_fn(|| received.try_recv().ok())
        .map(|frame| match frame {
            ServerFrame::Update { update, .. } => update,
            ServerFrame::Response { .. } => panic!("a response from the hub"),
        })
        .collect()
}

fn totals(added: u64) -> ChangeTotals {
    ChangeTotals {
        files: 1,
        added,
        ..ChangeTotals::default()
    }
}

fn file(added: u64) -> FileChange {
    FileChange {
        path: "a.txt".to_owned(),
        status: FileStatus::Modified,
        lines: Some(ensemblr_protocol::LineCounts { added, removed: 0 }),
    }
}

#[test]
fn many_changes_between_flushes_make_one_update() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let (subscriber, mut received) = subscriber(1, 1, 16);
    let (_, workspaces, _) = hub.subscribe_summaries(subscriber);
    assert_eq!(workspaces.len(), 1);

    for added in 1..=50 {
        hub.put_changes(id, totals(added), vec![file(added)]);
    }
    hub.flush();

    let updates = updates(&mut received);
    assert_eq!(updates.len(), 1);
    let Update::WorkspaceChanged { summary } = &updates[0] else {
        panic!("{updates:?}");
    };
    assert_eq!(summary.changes, Some(totals(50)));
    hub.flush();
    assert!(updates_are_empty(&mut received));
}

fn updates_are_empty(received: &mut mpsc::Receiver<ServerFrame>) -> bool {
    updates(received).is_empty()
}

#[test]
fn a_full_queue_keeps_the_latest_until_there_is_room() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let (subscriber, mut received) = subscriber(1, 1, 1);
    hub.subscribe_detail(id, subscriber).unwrap();

    hub.put_changes(id, totals(1), vec![file(1)]);
    hub.flush();
    hub.put_changes(id, totals(2), vec![file(2)]);
    hub.flush();
    hub.put_changes(id, totals(3), vec![file(3)]);
    hub.flush();

    let first = updates(&mut received);
    assert!(
        matches!(&first[..], [Update::Detail { detail }] if detail.summary.changes == Some(totals(1)))
    );
    hub.flush();
    let latest = updates(&mut received);
    assert!(
        matches!(&latest[..], [Update::Detail { detail }] if detail.files == [file(3)]),
        "{latest:?}"
    );
}

#[test]
fn a_detail_with_more_changed_files_than_the_cap_is_cut_and_the_total_stays() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let (subscriber, mut received) = subscriber(1, 1, 4);
    hub.subscribe_detail(id, subscriber).unwrap();

    let many = super::MOST_DETAIL_FILES + 7;
    let totals = ChangeTotals {
        files: u32::try_from(many).unwrap(),
        ..ChangeTotals::default()
    };
    hub.put_changes(id, totals, vec![file(1); many]);
    hub.flush();

    let sent = updates(&mut received);
    let [Update::Detail { detail }] = &sent[..] else {
        panic!("{sent:?}");
    };
    assert_eq!(detail.files.len(), super::MOST_DETAIL_FILES);
    assert_eq!(detail.summary.changes, Some(totals));
}

#[test]
fn a_subscriber_whose_client_has_gone_is_dropped() {
    let hub = Hub::new();
    let (subscriber, received) = subscriber(1, 1, 4);
    hub.subscribe_summaries(subscriber);
    drop(received);

    hub.put_workspace(detail(workspace_id(1), "bach"));
    hub.flush();

    assert!(hub.lock().summaries.is_empty());
    assert_eq!(hub.unsubscribe(ConnectionId(1), RequestId(1)), None);
}

#[test]
fn a_follower_gets_details_and_finally_the_removal() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let (subscriber, mut received) = subscriber(1, 7, 8);
    let (_, first) = hub.subscribe_detail(id, subscriber).unwrap();
    assert!(first);

    hub.put_watch(id, WatchState::Watching);
    hub.flush();
    hub.remove_workspace(id);
    hub.flush();
    hub.put_workspace(detail(id, "bach"));
    hub.flush();

    let updates = updates(&mut received);
    assert!(
        matches!(
            &updates[..],
            [Update::Detail { detail }, Update::WorkspaceRemoved { workspace }]
                if detail.watch == WatchState::Watching && *workspace == id
        ),
        "{updates:?}"
    );
    assert_eq!(hub.disconnected(ConnectionId(1)), [id]);
    assert!(!hub.followed(id));
}

#[test]
fn the_lifecycle_cannot_overwrite_what_the_stats_found() {
    let hub = Hub::new();
    let id = workspace_id(1);
    hub.put_changes(id, totals(3), vec![file(3)]);
    hub.put_watch(id, WatchState::Watching);
    let mut stale = detail(id, "bach");
    stale.summary.changes = Some(totals(9));
    hub.put_workspace(stale);

    assert_eq!(hub.changes(id), Some(totals(3)));
    assert_eq!(hub.summaries()[0].changes, Some(totals(3)));
    let (subscriber, _received) = subscriber(1, 1, 1);
    let (detail, _) = hub.subscribe_detail(id, subscriber).unwrap();
    assert_eq!(
        (detail.files, detail.watch),
        (vec![file(3)], WatchState::Watching)
    );
}

#[test]
fn projects_come_before_their_workspaces_and_unsubscribing_names_the_unfollowed() {
    let hub = Hub::new();
    let (summaries, mut received) = subscriber(1, 1, 8);
    hub.subscribe_summaries(summaries);
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    hub.put_project(ensemblr_protocol::ProjectInfo {
        id: project_id(),
        name: ensemblr_core::ProjectName::new("concierge").unwrap(),
        remote: None,
        path: PathBuf::from("/nowhere"),
        cloned: false,
        origin: None,
        origin_url: None,
        forge: None,
    });
    hub.flush();
    let added = updates(&mut received);
    assert!(
        matches!(
            &added[..],
            [
                Update::ProjectChanged { .. },
                Update::WorkspaceChanged { .. }
            ]
        ),
        "{added:?}"
    );

    hub.remove_project(project_id());
    hub.flush();
    let removed = updates(&mut received);
    assert!(
        matches!(&removed[..], [Update::ProjectRemoved { .. }]),
        "{removed:?}"
    );

    let (one, _first) = subscriber(2, 1, 1);
    let (two, _second) = subscriber(2, 2, 1);
    hub.subscribe_detail(id, one).unwrap();
    assert!(!hub.subscribe_detail(id, two).unwrap().1);
    assert_eq!(hub.unsubscribe(ConnectionId(2), RequestId(1)), Some(vec![]));
    assert_eq!(
        hub.unsubscribe(ConnectionId(2), RequestId(2)),
        Some(vec![id])
    );
    assert_eq!(hub.unsubscribe(ConnectionId(2), RequestId(2)), None);
}

#[test]
fn the_hub_keeps_the_harnesses_it_was_given() {
    let hub = Hub::new();
    let codex = ensemblr_protocol::HarnessInfo {
        harness: ensemblr_core::HarnessId::Codex,
        readiness: ensemblr_protocol::Readiness::NotSignedIn,
        program: None,
        can_branch: true,
    };

    hub.put_harnesses(vec![codex.clone()]);

    assert_eq!(hub.harnesses(), [codex]);
}

#[test]
fn a_change_from_a_thread_outside_the_runtime_still_reaches_its_follower() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_time()
        .build()
        .unwrap();
    let hub = runtime.block_on(async { Hub::new() });
    let id = workspace_id(1);
    hub.put_workspace(detail(id, "bach"));
    let (subscriber, mut received) = subscriber(1, 1, 16);
    hub.subscribe_detail(id, subscriber).unwrap();

    // A terminal's status comes from its own thread, as `exit` does.
    let from_thread = hub.clone();
    std::thread::spawn(move || from_thread.put_changes(id, totals(1), vec![file(1)]))
        .join()
        .unwrap();

    let frame = runtime.block_on(async {
        tokio::time::timeout(std::time::Duration::from_secs(2), received.recv()).await
    });
    assert!(
        matches!(
            frame,
            Ok(Some(ServerFrame::Update {
                update: Update::Detail { .. },
                ..
            }))
        ),
        "{frame:?}"
    );
}
