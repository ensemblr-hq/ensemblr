//! One scripted Session through the daemon, read back through the client
//! (phase 5's end-to-end test, plan §5.1): `StartSession` starts the fake
//! Harness, its events go through the actor, the normalizer and the hub to
//! the client's subscriptions, and its entries through the batched writer
//! into the `timeline` table, which reads back the same after a shutdown.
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

use std::path::Path;
use std::time::Duration;

use ensemblr_client::{
    Client, LiveBlock, NewWorkspace, SessionChange, SessionEvent, SessionState,
    SessionSubscription, SessionView, SourceRequest, WorkspacesEvent, WorkspacesSubscription,
};
use ensemblr_core::failure::{DetailSource, FailureDetail};
use ensemblr_core::followup::Disposition;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::timeline::{
    EntryKind, SubagentOutcome, TaskItem, TaskStatus, TimelineEntry, TurnFailure,
};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_daemon::{Config, Daemon};
use ensemblr_fake_harness::FakeConfig;
use serde_json::json;
use support::Fixture;
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(30);

/// A daemon with the fake at rate 50, a client, and a Workspace to open
/// Sessions in.
struct World {
    fixture: Fixture,
    daemon: Daemon,
    client: Client,
    workspace: WorkspaceId,
}

/// The daemon's config: the fixture's, with the bench's scripts at rate 50.
fn config(fixture: &Fixture) -> Config {
    config_at(fixture, 50.0)
}

/// The daemon's config: the fixture's, with the bench's scripts at `rate`.
fn config_at(fixture: &Fixture, rate: f64) -> Config {
    let scripts = ensemblr_fake_harness::load_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scripts"),
    )
    .unwrap();
    Config {
        fake: Some(FakeConfig {
            rate,
            ..FakeConfig::new(scripts)
        }),
        ..fixture.config()
    }
}

async fn world() -> World {
    world_at(50.0).await
}

/// [`world`] with the fake at `rate`.
async fn world_at(rate: f64) -> World {
    let fixture = Fixture::new();
    let daemon = Daemon::start(config_at(&fixture, rate)).await.unwrap();
    let client = Client::connect(daemon.socket(), "fake session test")
        .await
        .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    let workspace = client
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap()
        .summary
        .id;
    World {
        fixture,
        daemon,
        client,
        workspace,
    }
}

/// What one Session showed and stored.
struct Played {
    /// The states its summary went through on `SessionsChanged`.
    summaries: Vec<SessionState>,
    /// What its own subscription folded to.
    followed: Followed,
    /// Its `timeline` rows, read after the daemon stopped.
    stored: Vec<TimelineEntry>,
}

/// Plays `script` in a new Workspace, until the Session's turn ends, and
/// stops the daemon.
async fn play(script: &str) -> Played {
    play_in(script, None, 50.0).await
}

/// Plays `script` at `rate` in a new Workspace of Permission mode `mode`,
/// until the Session's turn ends, and stops the daemon.
async fn play_in(script: &str, mode: Option<PermissionMode>, rate: f64) -> Played {
    let World {
        fixture,
        daemon,
        client,
        workspace,
    } = world_at(rate).await;
    if mode.is_some() {
        client.set_permission_mode(workspace, mode).await.unwrap();
    }
    let mut summaries = client.subscribe_workspaces().await.unwrap();

    let started = client
        .start_session(workspace, format!("fake/{script}"), "go")
        .await
        .unwrap();
    let mut subscription = client.subscribe_session(started.id).await.unwrap();

    let states = summary_states(&mut summaries, started.id).await;
    let mut followed = Followed::from(subscription.view().clone());
    // The answer may trail `SessionsChanged` on the wire, but the view was read after it.
    followed.states.insert(0, started.state);
    follow(&mut subscription, &mut followed, |followed| {
        ended(followed.view.summary.state)
    })
    .await;
    drop((subscription, summaries, client));
    daemon.shutdown().await;
    Played {
        summaries: states,
        followed,
        stored: stored(&fixture, started.id),
    }
}

/// Whether a turn in `state` has ended.
const fn ended(state: SessionState) -> bool {
    matches!(state, SessionState::Idle | SessionState::Failed { .. })
}

/// The states `session`'s summary takes on `SessionsChanged`, until its
/// turn ends.
async fn summary_states(
    summaries: &mut WorkspacesSubscription,
    session: SessionId,
) -> Vec<SessionState> {
    let mut states = Vec::new();
    while !states.last().copied().is_some_and(ended) {
        let event = timeout(PATIENCE, summaries.next()).await.unwrap().unwrap();
        if let WorkspacesEvent::SessionsChanged(changed) = event {
            let ours = changed.into_iter().filter(|summary| summary.id == session);
            states.extend(ours.map(|summary| summary.state));
        }
    }
    states
}

/// A Session subscription's view, folded from its changes.
struct Followed {
    view: SessionView,
    /// Every state the subscription saw, the view's first; in [`play`],
    /// after the `StartSession` answer's.
    states: Vec<SessionState>,
    /// Each text or thinking block an entry completed: what its appends
    /// added up to, and the entry's text.
    completed: Vec<(String, String)>,
}

impl From<SessionView> for Followed {
    fn from(view: SessionView) -> Self {
        Self {
            states: vec![view.summary.state],
            view,
            completed: Vec::new(),
        }
    }
}

/// Folds what `subscription` reports into `followed` until `done` says so.
async fn follow(
    subscription: &mut SessionSubscription,
    followed: &mut Followed,
    done: impl Fn(&Followed) -> bool,
) {
    while !done(followed) {
        match timeout(PATIENCE, subscription.next())
            .await
            .unwrap()
            .unwrap()
        {
            SessionEvent::Changes(changes) => {
                for change in changes {
                    followed.change(change);
                }
            }
            SessionEvent::Resync(view) => {
                followed.states.push(view.summary.state);
                followed.view = *view;
            }
            other => panic!("the subscription reported {other:?}"),
        }
    }
}

impl Followed {
    /// Applies a Session update to the recorded subscriber view.
    fn change(&mut self, change: SessionChange) {
        let live = &mut self.view.live;
        match change {
            SessionChange::Begin { block, kind } => live.push(LiveBlock {
                block,
                kind,
                text: String::new(),
            }),
            SessionChange::Append { block, text } => {
                let open = live.iter_mut().find(|live| live.block == block);
                open.expect("an append to a block that began")
                    .text
                    .push_str(&text);
            }
            SessionChange::Entry { entry, completes } => {
                let position = live.iter().position(|live| Some(live.block) == completes);
                if let Some(appended) = position.map(|position| live.remove(position).text)
                    && let EntryKind::Text { text, .. } | EntryKind::Thinking { text, .. } =
                        &entry.kind
                {
                    self.completed.push((appended, text.clone()));
                }
                self.view.entries.push(entry);
            }
            SessionChange::Summary { summary } => {
                self.states.push(summary.state);
                self.view.summary = summary;
            }
            SessionChange::Detail { detail } => self.view.detail = *detail,
            SessionChange::Activity(_) => {}
        }
    }
}

/// `session`'s rows in the `timeline` table, in order.
fn stored(fixture: &Fixture, session: SessionId) -> Vec<TimelineEntry> {
    let store = rusqlite::Connection::open(fixture.places.database()).unwrap();
    let mut select = store
        .prepare("SELECT body FROM timeline WHERE session = ?1 ORDER BY seq")
        .unwrap();
    select
        .query_map([session.to_string()], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|body| serde_json::from_str(&body.unwrap()).unwrap())
        .collect()
}

/// Whether `states` never go back: starting, then running or waiting for
/// approval, then ended.
fn in_order(states: &[SessionState]) -> bool {
    let rank = |state: &SessionState| match state {
        SessionState::Starting => 0,
        SessionState::Running | SessionState::AwaitingApproval | SessionState::AwaitingAnswer => 1,
        SessionState::Idle
        | SessionState::Failed { .. }
        | SessionState::Closed
        | SessionState::AwaitingPlanReview => 2,
    };
    states
        .windows(2)
        .all(|pair| rank(&pair[0]) <= rank(&pair[1]))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_runs_a_turn_through_the_daemon_and_its_entries_are_stored() {
    let played = play("e2e").await;

    // A whole turn may fit in one frame, which shows only its latest state.
    assert!(in_order(&played.summaries), "{:?}", played.summaries);
    assert_eq!(played.summaries.last(), Some(&SessionState::Idle));
    let entries = &played.followed.view.entries;
    assert_eq!(
        entries
            .first()
            .map(|entry| (untaken(&entry.kind), entry.turn)),
        Some((prompt("go"), 1))
    );
    for (appended, text) in &played.followed.completed {
        assert_eq!(appended, text);
    }
    assert_eq!(played.followed.view.live.len(), 0);
    assert_eq!(&played.stored, entries);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_message_runs_the_next_turn_and_a_restarted_daemon_resumes_the_session() {
    let World {
        fixture,
        daemon,
        client,
        workspace,
    } = world().await;
    let id = client
        .start_session(workspace, "fake/e2e", "go")
        .await
        .unwrap()
        .id;
    let mut subscription = client.subscribe_session(id).await.unwrap();
    let mut followed = Followed::from(subscription.view().clone());
    follow(&mut subscription, &mut followed, |followed| {
        ended(followed.view.summary.state)
    })
    .await;

    client.send_message(id, "again").await.unwrap();
    follow(&mut subscription, &mut followed, |followed| {
        let last = followed.view.entries.last();
        last.is_some_and(|entry| {
            entry.turn == 2 && !matches!(entry.kind, EntryKind::UserPrompt { .. })
        }) && ended(followed.view.summary.state)
    })
    .await;
    // Nothing runs, so there is nothing to stop.
    client.interrupt_session(id).await.unwrap();

    let prompts: Vec<_> = followed
        .view
        .entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::UserPrompt { text, .. } => Some((text.as_str(), entry.turn)),
            _ => None,
        })
        .collect();
    assert_eq!(prompts, [("go", 1), ("again", 2)]);
    let count = u64::try_from(followed.view.entries.len()).unwrap();
    let metrics = timeout(PATIENCE, async {
        loop {
            let metrics = client.metrics().await.unwrap();
            if metrics.entries_stored >= count {
                return metrics;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert!(metrics.events_in > metrics.deltas_in && metrics.deltas_in > 0);
    assert!(metrics.frames_out > 0 && metrics.bytes_out > metrics.frames_out);
    assert!((1..=count).contains(&metrics.store_commits));
    assert_eq!(
        (
            metrics.entries_stored,
            metrics.store_failures,
            metrics.sessions
        ),
        (count, 0, 1)
    );
    let late = client.subscribe_workspaces().await.unwrap();
    assert!(late.sessions().iter().any(|summary| summary.id == id));
    drop((subscription, late, client));
    daemon.shutdown().await;

    let daemon = Daemon::start(config(&fixture)).await.unwrap();
    let client = Client::connect(daemon.socket(), "fake session test")
        .await
        .unwrap();
    let summaries = client.subscribe_workspaces().await.unwrap();
    let restored = summaries
        .sessions()
        .iter()
        .find(|summary| summary.id == id)
        .map(|summary| (summary.state, summary.model.clone()));
    assert_eq!(
        restored,
        Some((SessionState::Idle, Some("fake/e2e".to_owned())))
    );
    let before = stored(&fixture, id).len();
    assert_eq!(before, followed.view.entries.len());
    let resumed = resume(&client, id, before).await;
    drop((summaries, client));
    daemon.shutdown().await;
    assert_eq!(stored(&fixture, id).len(), before + resumed);
}

/// Sends `session`, which `before` entries hold and whose Harness doesn't
/// run, a message, and checks it runs a third turn after them. How many
/// entries the turn added.
async fn resume(client: &Client, session: SessionId, before: usize) -> usize {
    let mut subscription = client.subscribe_session(session).await.unwrap();
    let view = subscription.view().clone();
    assert_eq!((view.earlier, view.entries.len()), (true, 0));
    let mut resumed = Followed::from(view);

    let sent = client.send_message(session, "hello").await.unwrap();

    assert_eq!(sent, Disposition::Start);
    follow(&mut subscription, &mut resumed, |followed| {
        followed.view.entries.len() > 1 && ended(followed.view.summary.state)
    })
    .await;
    let first = &resumed.view.entries[0];
    assert_eq!(
        (untaken(&first.kind), first.seq.0, first.turn),
        (prompt("hello"), u64::try_from(before).unwrap() + 1, 3)
    );
    resumed.view.entries.len()
}

/// The user's prompt `text`, sent as a turn, with no attachments.
fn prompt(text: &str) -> EntryKind {
    EntryKind::UserPrompt {
        text: text.to_owned(),
        steered: false,
        tokens: Vec::new(),
        tray: Vec::new(),
        linked: Vec::new(),
        checkpoint: None,
        prompt_id: None,
        continued_by: None,
    }
}

/// `kind` without the checkpoint its turn took (phase 11), which is new
/// each run; a prompt must have taken one.
fn untaken(kind: &EntryKind) -> EntryKind {
    match kind.clone() {
        EntryKind::UserPrompt {
            text,
            steered,
            tokens,
            tray,
            linked,
            checkpoint,
            prompt_id,
            ..
        } => {
            assert!(checkpoint.is_some(), "the turn took no checkpoint");
            EntryKind::UserPrompt {
                text,
                steered,
                tokens,
                tray,
                linked,
                checkpoint: None,
                prompt_id,
                continued_by: None,
            }
        }
        kind => kind,
    }
}

/// `text` as a main-thread entry's kind.
fn text(text: &str) -> EntryKind {
    EntryKind::Text {
        text: text.to_owned(),
        incomplete: false,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_e2e_script_reads_back_entry_for_entry() {
    let played = play("e2e").await;

    let todo = json!({"todos": [{
        "content": "Write the parser",
        "status": "in_progress",
        "activeForm": "Writing the parser",
    }]});
    let agent = json!({
        "description": "Find the callers",
        "prompt": "Find the callers",
        "subagent_type": "general-purpose",
    });
    let call = |call: &str, tool: &str, input| EntryKind::ToolCall {
        call: call.to_owned(),
        tool: tool.to_owned(),
        input,
    };
    let result = |call: &str, output: &str| EntryKind::ToolResult {
        call: call.to_owned(),
        output: output.to_owned(),
        is_error: false,
        truncated: false,
    };
    let expected = [
        (prompt("go"), None),
        (
            EntryKind::Thinking {
                text: "The user wants the parser.".to_owned(),
                incomplete: false,
            },
            None,
        ),
        (text("I'll read the module first."), None),
        (
            call("call-1", "Read", json!({"file_path": "src/lib.rs"})),
            None,
        ),
        (result("call-1", "pub fn parse() {}"), None),
        (call("call-2", "TodoWrite", todo), None),
        (
            EntryKind::TaskList {
                items: vec![TaskItem {
                    content: "Write the parser".to_owned(),
                    status: TaskStatus::InProgress,
                    active_form: "Writing the parser".to_owned(),
                }],
            },
            None,
        ),
        (
            result("call-2", "Todos have been modified successfully."),
            None,
        ),
        (call("call-3", "Agent", agent), None),
        (
            EntryKind::SubagentStarted {
                call: "call-3".to_owned(),
                description: "Find the callers".to_owned(),
            },
            None,
        ),
        (text("One caller, in src/cli.rs."), Some("call-3")),
        (
            EntryKind::SubagentEnded {
                call: "call-3".to_owned(),
                outcome: SubagentOutcome::Completed,
                summary: "One caller.".to_owned(),
            },
            None,
        ),
        (text("Done."), None),
    ];
    let entries = &played.followed.view.entries;
    let read: Vec<_> = entries
        .iter()
        .map(|entry| (untaken(&entry.kind), entry.parent_call.as_deref()))
        .collect();
    assert_eq!(read, expected);
    let places: Vec<_> = entries
        .iter()
        .map(|entry| (entry.seq.0, entry.turn))
        .collect();
    assert_eq!(places, (1..=13).map(|seq| (seq, 1)).collect::<Vec<_>>());
    let running = |states: &[SessionState]| states.contains(&SessionState::Running);
    assert!(
        running(&played.summaries) || running(&played.followed.states),
        "{:?} {:?}",
        played.summaries,
        played.followed.states
    );
    assert_eq!(played.summaries.last(), Some(&SessionState::Idle));
    for (appended, text) in &played.followed.completed {
        assert_eq!(appended, text);
    }
    assert_eq!(&played.stored, entries);
}

/// The kinds of `played`'s entries, in order.
fn kinds(played: &Played) -> Vec<&EntryKind> {
    played
        .followed
        .view
        .entries
        .iter()
        .map(|entry| &entry.kind)
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_crash_fails_the_session_with_its_exit_code() {
    let played = play("crash").await;

    let failure = TurnFailure::Crash { exit: Some(101) };
    assert_eq!(
        played.summaries.last(),
        Some(&SessionState::Failed { failure })
    );
    assert_eq!(
        kinds(&played).last(),
        Some(&&EntryKind::Failure {
            failure,
            detail: FailureDetail::new(
                DetailSource::Stderr,
                "thread 'main' panicked: fake crash",
                None
            ),
        })
    );
    assert_eq!(played.stored, played.followed.view.entries);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rate_limit_fails_the_turn() {
    let played = play("rate-limit").await;

    let failure = TurnFailure::RateLimit { resets_at: None };
    assert_eq!(
        played.summaries.last(),
        Some(&SessionState::Failed { failure })
    );
    assert_eq!(
        kinds(&played).last(),
        Some(&&EntryKind::Failure {
            failure,
            detail: FailureDetail::new(
                DetailSource::Provider,
                "API Error: Rate limit reached, resets in 3600 s",
                None
            ),
        })
    );
    assert!(
        !kinds(&played).iter().any(
            |kind| matches!(kind, EntryKind::Text { text, .. } if text.starts_with("API Error"))
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unanswered_permission_request_is_withdrawn() {
    // Slow enough that the request waits long enough to be seen.
    let played = play_in("permission", Some(PermissionMode::ApprovalRequired), 5.0).await;

    let kinds = kinds(&played);
    let requested = kinds.iter().position(|kind| {
        **kind
            == EntryKind::ApprovalRequested {
                request: "perm-1".to_owned(),
                tool: "Bash".to_owned(),
                input: json!({"command": "cargo clean", "description": "Clean the build"}),
                reason: ensemblr_core::permission::AskReason::ApprovalRequired,
            }
    });
    let withdrawn = kinds.iter().position(|kind| {
        **kind
            == EntryKind::ApprovalWithdrawn {
                request: "perm-1".to_owned(),
            }
    });
    assert!(
        requested.is_some() && requested < withdrawn,
        "{requested:?} {withdrawn:?}"
    );
    let waited = |states: &[SessionState]| states.contains(&SessionState::AwaitingApproval);
    assert!(waited(&played.summaries) || waited(&played.followed.states));
    assert_eq!(played.summaries.last(), Some(&SessionState::Idle));
}
