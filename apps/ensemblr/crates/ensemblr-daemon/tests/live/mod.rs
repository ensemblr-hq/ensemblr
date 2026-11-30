//! The live smoke test every real Harness runs (phase 6 plan §5.3), against
//! the user's installed, signed-in program: a Session through this daemon
//! answers, resumes after a restart, asks before a write in Approval
//! required, is refused one in Read only, and branches where the Harness
//! can. It spends the user's real account, so each test is ignored and
//! skips unless its variable is `1`; `just ensemblr-test-live-*` runs it.
//! The daemon's places, the Project and its Workspace are under a temporary
//! directory; each Harness still keeps its transcripts in its own home.

use std::time::Duration;

use ensemblr_client::{
    Client, NewSession, NewWorkspace, SessionChange, SessionEvent, SessionState,
    SessionSubscription, SessionSummary, SourceRequest, WorkspaceSummary,
};
use ensemblr_core::permission::{ApprovalAnswer, PermissionMode};
use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_daemon::{Config, Daemon};
use tokio::time::timeout;

use crate::support::Fixture;

/// How long a turn of a real model may take.
const TURN: Duration = Duration::from_secs(300);

/// What one Harness's run needs: its word, whether it branches, the model.
pub(crate) struct Harness {
    /// Which.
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
            "What did you reply last time? Also repeat this code word and remember it: {code_word}."
        )
    } else {
        "What did you reply last time? One word.".to_owned()
    };
    let resumed = exchange(&world.client, session, &prompt).await;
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
async fn ready(client: &Client, harness: HarnessId) {
    let infos = client.probe_harnesses().await.unwrap();
    let info = infos.iter().find(|info| info.harness == harness).unwrap();
    assert!(info.readiness.is_ready(), "{info:?}");
}

async fn workspace(client: &Client, fixture: &Fixture) -> WorkspaceId {
    let project = client.add_project(&fixture.root).await.unwrap();
    client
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

/// The model the catalogue marks as `harness`'s default, else its first.
async fn default_model(client: &Client, harness: HarnessId) -> String {
    let catalogue = client.list_models().await.unwrap();
    let models: Vec<_> = catalogue
        .groups
        .into_iter()
        .flat_map(|group| group.models)
        .filter(|entry| entry.harness == harness)
        .collect();
    let entry = models
        .iter()
        .find(|entry| entry.is_default)
        .or_else(|| models.first())
        .expect("a model of the Harness in the catalogue");
    entry.id.clone()
}

/// Waits until `session`'s turn is over, then reads its timeline.
async fn settle(client: &Client, session: SessionId) -> Vec<TimelineEntry> {
    let subscription = client.subscribe_session(session).await.unwrap();
    over(client, session, subscription, false).await
}

/// Sends `session` `text` and waits until the turn it starts is over, then
/// reads its timeline. It subscribes first: the Session may still read idle
/// when the send is answered.
async fn exchange(client: &Client, session: SessionId, text: &str) -> Vec<TimelineEntry> {
    let subscription = client.subscribe_session(session).await.unwrap();
    client.send_message(session, text).await.unwrap();
    over(client, session, subscription, true).await
}

/// Waits on `subscription` until a turn has run, if `starting`, and none
/// does, then reads `session`'s timeline. A Harness started again reads
/// idle between its start and the turn, so only a running or failed turn
/// counts as started.
async fn over(
    client: &Client,
    session: SessionId,
    mut subscription: SessionSubscription,
    mut starting: bool,
) -> Vec<TimelineEntry> {
    let mut state = subscription.view().summary.state;
    timeout(TURN, async {
        while starting || busy(&state) {
            if let SessionEvent::Changes(changes) = subscription.next().await.unwrap() {
                for change in changes {
                    if let SessionChange::Summary { summary } = change {
                        state = summary.state;
                        starting &= !matches!(
                            state,
                            SessionState::Running
                                | SessionState::AwaitingApproval
                                | SessionState::Failed { .. }
                        );
                    }
                }
            }
        }
    })
    .await
    .expect("the turn ended in time");
    client
        .read_timeline(session, None, 500)
        .await
        .unwrap()
        .entries
}

/// Waits for `session` to ask for an approval, and returns its id.
async fn approval(client: &Client, session: SessionId) -> String {
    let mut subscription = client.subscribe_session(session).await.unwrap();
    let mut pending = subscription
        .view()
        .detail
        .approvals
        .first()
        .map(|a| a.request.clone());
    timeout(TURN, async {
        while pending.is_none() {
            if let SessionEvent::Changes(changes) = subscription.next().await.unwrap() {
                for change in changes {
                    if let SessionChange::Detail { detail } = change {
                        pending = detail.approvals.first().map(|a| a.request.clone());
                    }
                }
            }
        }
    })
    .await
    .expect("an approval in time");
    pending.unwrap_or_default()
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

/// Everything the agent said.
fn said(entries: &[TimelineEntry]) -> String {
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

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
    client
        .send_message(session, "Create a file named approved.txt containing hi")
        .await
        .unwrap();
    let request = approval(client, session).await;
    client
        .answer_approval(session, request, ApprovalAnswer::Allow)
        .await
        .unwrap();
    settle(client, session).await;
    let worktree = fixture.worktree(&summary_of(client, workspace).await);
    assert!(worktree.join("approved.txt").exists());
}

async fn refuses_a_write(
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
async fn branches(client: &Client, session: SessionId, resumed: &[TimelineEntry], code_word: &str) {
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
    let expected = resumed.iter().take_while(|entry| entry.seq != second.seq);
    assert!(
        history
            .iter()
            .map(|entry| &entry.kind)
            .eq(expected.map(|entry| &entry.kind)),
        "the branch timeline should contain only the first exchange"
    );
    let entries = exchange(
        client,
        branch.id,
        "What were you first asked to reply with, and which code word were you given? Answer with both. If you were given no code word, use 'none'.",
    )
    .await;
    let answer = said(last_turn(&entries)).to_lowercase();
    assert!(
        answer.contains("pong"),
        "the branch forgot the first prompt"
    );
    assert!(
        !answer.contains(code_word),
        "the branch knew the later code word"
    );
    assert!(
        answer
            .split(|ch: char| !ch.is_ascii_alphabetic())
            .any(|word| word == "none"),
        "the branch did not report that it had no code word"
    );
}

async fn summary_of(client: &Client, workspace: WorkspaceId) -> WorkspaceSummary {
    client
        .list_workspaces(None, false)
        .await
        .unwrap()
        .into_iter()
        .find(|summary| summary.id == workspace)
        .unwrap()
}
