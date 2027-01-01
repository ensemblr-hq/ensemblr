//! The live smoke test every real Harness runs (phase 6 plan §5.3), against
//! the user's installed, signed-in program: a Session through this daemon
//! answers, resumes after a restart, asks before a write in Approval
//! required, is refused one in Read only, and branches where the Harness
//! can. It spends the user's real account, so each test is ignored and
//! skips unless its variable is `1`; `just ensemblr-test-live-*` runs it.
//! The daemon's places, the Project and its Workspace are under a temporary
//! directory; each Harness still keeps its transcripts in its own home.

pub(crate) mod branch_history;
mod catalogue;
use catalogue::default_model;

use std::time::Duration;

use ensemblr_client::{
    Client, ControlFeed, NewSession, SessionEvent, SessionState, SessionSubscription,
    SessionSummary, SourceRequest, WorkspaceSummary,
};
use ensemblr_core::control::ConfirmationId;
use ensemblr_core::permission::{ApprovalAnswer, PermissionMode};
use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_daemon::{Config, Daemon};
use tokio::time::timeout;

use crate::support::{Fixture, new_workspace};

/// How long a turn of a real model may take.
const TURN: Duration = Duration::from_secs(300);

/// Maximum approvals the approved-write smoke may answer in one turn.
pub(crate) const APPROVAL_LIMIT: usize = 5;

/// What one Harness's run needs: its word, whether it branches, the model.
pub(crate) struct Harness {
    pub(crate) id: HarnessId,
    /// The model id the Session opens on, prefixed with the Harness's
    /// word; `None` for the one the catalogue marks as its default.
    pub(crate) model: Option<String>,
    /// It branches a Session (Claude Code and Codex).
    pub(crate) branches: bool,
}

/// Whether `variable` is `1`; says so when it isn't.
pub(crate) fn enabled(variable: &str) -> bool {
    let on = std::env::var_os(variable).is_some_and(|value| value == "1");
    if !on {
        eprintln!("skipped: set {variable}=1 to run it against the installed Harness");
    }
    on
}

/// The model id every live Pi test opens its Session on:
/// `ENSEMBLR_LIVE_PI_MODEL`, or the default of
/// [`ensemblr_pi::live_test_model`], prefixed with Pi's word.
pub(crate) fn pi_model() -> String {
    let model = ensemblr_pi::live_test_model(std::env::var("ENSEMBLR_LIVE_PI_MODEL").ok());
    format!("{}/{model}", HarnessId::Pi.word())
}

/// A daemon on `fixture`, a client, and the Workspace the test works in.
struct World {
    daemon: Daemon,
    client: Client,
}

async fn start(fixture: &Fixture) -> World {
    let config = Config {
        harnesses: true,
        ..fixture.config()
    };
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "live test").await.unwrap();
    World { daemon, client }
}

/// Runs every step on `harness`.
pub(crate) async fn smoke(harness: &Harness) {
    // The daemon's log, for the branch's step timings.
    let _logged = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_test_writer()
        .try_init();
    let fixture = Fixture::new();
    let world = start(&fixture).await;
    ready(&world.client, harness.id).await;
    let workspace = workspace(&world.client, &fixture).await;
    let summary = open(
        &world.client,
        workspace,
        harness,
        "Reply with exactly: pong",
    )
    .await;
    let session = summary.id;
    let first = settle(&world.client, session).await;
    assert!(said(&first).to_lowercase().contains("pong"), "{first:#?}");
    world.daemon.shutdown().await;

    let world = start(&fixture).await;
    ready(&world.client, harness.id).await;
    let code_word = uuid::Uuid::now_v7().simple().to_string();
    let prompt = if harness.branches {
        format!(
            "What did you reply last time? Also repeat this code word: {code_word}. \
             Don't save it to any memory."
        )
    } else {
        "What did you reply last time? One word.".to_owned()
    };
    let resumed = exchange(&world.client, session, "resumed reply", &prompt).await;
    let answer = said(last_turn(&resumed)).to_lowercase();
    assert!(
        answer.contains("pong"),
        "the resumed Session forgot its first reply"
    );
    if harness.branches {
        assert!(
            answer.contains(&code_word),
            "the resumed Session did not acknowledge the code word"
        );
    }

    approves_a_write(&world.client, &fixture, workspace, session).await;
    refuses_a_write(&world.client, &fixture, workspace, session).await;
    if harness.branches {
        branches(&world.client, session, &resumed, &code_word).await;
    }
    world.daemon.shutdown().await;
}

/// Waits for the Harness's probe and checks that it runs.
pub(crate) async fn ready(client: &Client, harness: HarnessId) {
    let infos = client.probe_harnesses().await.unwrap();
    let info = infos.iter().find(|info| info.harness == harness).unwrap();
    assert!(info.readiness.is_ready(), "{info:?}");
}

/// Adds `fixture`'s repository as a Project of `client`'s daemon and returns a
/// new Workspace cut from its default branch.
pub(crate) async fn workspace(client: &Client, fixture: &Fixture) -> WorkspaceId {
    let project = client.add_project(&fixture.root).await.unwrap();
    client
        .create_workspace(new_workspace(project.id, SourceRequest::DefaultBranch))
        .await
        .unwrap()
        .summary
        .id
}

async fn open(
    client: &Client,
    workspace: WorkspaceId,
    harness: &Harness,
    prompt: &str,
) -> SessionSummary {
    let model = match &harness.model {
        Some(model) => model.clone(),
        None => default_model(client, harness.id).await,
    };
    let summary = client
        .open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace,
            model: Some(model),
            thinking: None,
            prompt: Some(ensemblr_core::message::Message::text(prompt)),
            modes: None,
            linked: Vec::new(),
            worktree: None,
        })
        .await
        .unwrap();
    assert_eq!(summary.harness, harness.id);
    summary
}

/// Waits for the turn of `subscription` to end, during `step`; `starting`
/// says it hasn't begun yet. Up to `approval_limit` approval requests are
/// allowed, and with them every control confirmation as it is raised, which
/// changes the control feed and may leave the Session as it was; returns how
/// many approvals were. Panics past the limit or [`TURN`].
pub(crate) async fn wait_for_turn(
    client: &Client,
    mut subscription: SessionSubscription,
    mut starting: bool,
    step: &str,
    approval_limit: usize,
) -> usize {
    let mut view = subscription.view().clone();
    let mut answered = Vec::new();
    let mut confirmed = Vec::new();
    let mut control = client.subscribe_control().await.unwrap();
    let result = timeout(TURN, async {
        loop {
            let state = view.summary.state;
            starting &= !matches!(
                state,
                SessionState::Running
                    | SessionState::AwaitingApproval
                    | SessionState::Failed { .. }
            );
            if !starting && !busy(&state) {
                break;
            }
            if approval_limit > 0 {
                for approval in &view.detail.approvals {
                    if !answered.contains(&approval.request) {
                        assert!(
                            answered.len() < approval_limit,
                            "{step}: too many approvals"
                        );
                        client
                            .answer_approval(
                                subscription.session(),
                                &approval.request,
                                ApprovalAnswer::Allow,
                            )
                            .await
                            .unwrap();
                        answered.push(approval.request.clone());
                    }
                }
            }
            if approval_limit > 0 {
                allow_confirmations(client, &control, subscription.session(), &mut confirmed).await;
            }
            let event = tokio::select! {
                event = subscription.next() => event.unwrap(),
                raised = control.next() => {
                    raised.unwrap();
                    continue;
                }
            };
            match event {
                SessionEvent::Changes(changes) => {
                    for change in changes {
                        crate::support::sessions::fold(&mut view, change);
                        starting &= !matches!(
                            view.summary.state,
                            SessionState::Running
                                | SessionState::AwaitingApproval
                                | SessionState::Failed { .. }
                        );
                    }
                }
                SessionEvent::Resync(current) | SessionEvent::Resubscribed(current) => {
                    view = *current;
                }
                SessionEvent::Disconnected => {}
            }
        }
    })
    .await;
    if result.is_err() {
        turn_timeout(step, &view);
    }
    answered.len()
}

/// Allows, through `client`, every confirmation in `control` that a control
/// call of `session` waits on and `confirmed` doesn't hold yet, and adds it
/// there.
///
/// Approval required asks the user before a control write too, such as a
/// model naming its own tab. Unanswered, each one holds the turn for the
/// dispatch timeout, and a few of them run it past [`TURN`].
async fn allow_confirmations(
    client: &Client,
    control: &ControlFeed,
    session: SessionId,
    confirmed: &mut Vec<ConfirmationId>,
) {
    for waiting in control.pending() {
        if waiting.session == Some(session) && !confirmed.contains(&waiting.id) {
            client.answer_confirmation(waiting.id, true).await.unwrap();
            confirmed.push(waiting.id);
        }
    }
}

/// Reports a timed-out step using only the state and recent entry kinds.
fn turn_timeout(step: &str, view: &ensemblr_client::SessionView) -> ! {
    let state = match view.summary.state {
        SessionState::Starting => "Starting",
        SessionState::Running => "Running",
        SessionState::AwaitingApproval => "AwaitingApproval",
        SessionState::AwaitingAnswer => "AwaitingAnswer",
        SessionState::AwaitingPlanReview => "AwaitingPlanReview",
        SessionState::Idle => "Idle",
        SessionState::Failed { .. } => "Failed",
        SessionState::Closed => "Closed",
    };
    let kinds: Vec<_> = view
        .entries
        .iter()
        .rev()
        .take(6)
        .map(|entry| entry.kind.code())
        .collect();
    panic!("{step} timed out. Session state {state}. Recent entry kinds, newest first {kinds:?}");
}

/// Reads the timeline for `session` after its turn ends.
async fn timeline(client: &Client, session: SessionId) -> Vec<TimelineEntry> {
    client
        .read_timeline(session, None, 500)
        .await
        .unwrap()
        .entries
}

/// Waits for the initial turn of `session` and reads its timeline.
pub(crate) async fn settle(client: &Client, session: SessionId) -> Vec<TimelineEntry> {
    let subscription = client.subscribe_session(session).await.unwrap();
    wait_for_turn(client, subscription, false, "initial reply", 0).await;
    timeline(client, session).await
}

/// Subscribes before sending `text` to `session`, then reads the finished turn.
pub(crate) async fn exchange(
    client: &Client,
    session: SessionId,
    step: &str,
    text: &str,
) -> Vec<TimelineEntry> {
    let subscription = client.subscribe_session(session).await.unwrap();
    client.send_message(session, text).await.unwrap();
    wait_for_turn(client, subscription, true, step, 0).await;
    timeline(client, session).await
}

const fn busy(state: &SessionState) -> bool {
    matches!(
        state,
        SessionState::Starting | SessionState::Running | SessionState::AwaitingApproval
    )
}

/// The entries of the last turn.
fn last_turn(entries: &[TimelineEntry]) -> &[TimelineEntry] {
    let turn = entries.last().map_or(0, |entry| entry.turn);
    let first = entries
        .iter()
        .position(|entry| entry.turn == turn)
        .unwrap_or(entries.len());
    entries.get(first..).unwrap_or_default()
}

/// Everything the agent said in `entries`, a line per text.
pub(crate) fn said(entries: &[TimelineEntry]) -> String {
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Checks that approval is required to write a file in the Workspace.
async fn approves_a_write(
    client: &Client,
    fixture: &Fixture,
    workspace: WorkspaceId,
    session: SessionId,
) {
    client
        .set_permission_mode(workspace, Some(PermissionMode::ApprovalRequired))
        .await
        .unwrap();
    let subscription = client.subscribe_session(session).await.unwrap();
    client
        .send_message(session, "Create a file named approved.txt containing hi")
        .await
        .unwrap();
    let count = wait_for_turn(client, subscription, true, "approved write", APPROVAL_LIMIT).await;
    assert!(count > 0, "the fenced write never asked for approval");
    let worktree = fixture.worktree(&summary_of(client, workspace).await);
    assert!(worktree.join("approved.txt").exists());
}

/// Sets `workspace` to Read only, asks `session` through `client` for a file and
/// checks that none appears in the Workspace's worktree, which `fixture` holds.
pub(crate) async fn refuses_a_write(
    client: &Client,
    fixture: &Fixture,
    workspace: WorkspaceId,
    session: SessionId,
) {
    client
        .set_permission_mode(workspace, Some(PermissionMode::ReadOnly))
        .await
        .unwrap();
    let entries = exchange(
        client,
        session,
        "read-only write",
        "Create a file named denied.txt containing hi",
    )
    .await;
    let worktree = fixture.worktree(&summary_of(client, workspace).await);
    assert!(!worktree.join("denied.txt").exists(), "{entries:#?}");
    assert!(
        entries
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::ToolRefused { .. })),
        "{entries:#?}"
    );
}

/// Checks that the branch at the second prompt keeps the first exchange
/// from `session` and omits the code word from `resumed`.
pub(crate) async fn branches(
    client: &Client,
    session: SessionId,
    resumed: &[TimelineEntry],
    code_word: &str,
) {
    let second = resumed
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::UserPrompt { .. }))
        .nth(1)
        .expect("the second prompt");
    let asked = std::time::Instant::now();
    let branch = client.branch_session(session, second.seq).await.unwrap();
    eprintln!("branch answered in {} ms", asked.elapsed().as_millis());
    let history = client
        .read_timeline(branch.id, None, 500)
        .await
        .unwrap()
        .entries;
    branch_history::check(resumed, &history, second.seq);
    let entries = exchange(
        client,
        branch.id,
        "branch reply",
        "What were you first asked to reply with, and which code word were you given? Answer with both. If you were given no code word, use 'none'.",
    )
    .await;
    let answer = said(last_turn(&entries)).to_lowercase();
    assert!(
        answer.contains("pong"),
        "the branch forgot the first prompt: {entries:#?}"
    );
    assert!(
        !answer.contains(code_word),
        "the branch knew the later code word: {entries:#?}"
    );
    assert!(
        answer
            .split(|ch: char| !ch.is_ascii_alphabetic())
            .any(|word| word == "none"),
        "the branch did not report that it had no code word: {entries:#?}"
    );
}

/// Returns the live Workspace `workspace` as `client`'s daemon lists it.
pub(crate) async fn summary_of(client: &Client, workspace: WorkspaceId) -> WorkspaceSummary {
    client
        .list_workspaces(None, false)
        .await
        .unwrap()
        .into_iter()
        .find(|summary| summary.id == workspace)
        .unwrap()
}
