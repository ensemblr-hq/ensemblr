//! Sessions: one Harness per running Session, its events turned into
//! timeline entries and live blocks, the entries batched into the store,
//! and both published to the Session's subscribers (phase 5 seeds it,
//! phase 6 grows it for Claude Code, Codex and Pi).
//!
//! The daemon picks the Harness from the model id (`fake/<script>`,
//! `ensemblr_core::session::resolve`, ADR 0110). The fake goes through the
//! same path as every other Harness: nothing outside the Harness enum
//! knows it is fake.
//!
//! The layout (phase 5, which phase 6 extends; the phase 6 contracts say
//! which Builder owns each file):
//!
//! - this file: [`Sessions`], the requests ([`handle`] and its parts,
//!   [`subscribe`]), the daemon's start and stop (B);
//! - `actor`: one task per running Session (B);
//! - `harness`: the enums over each Harness's backend and session (A);
//! - `harnesses`: which Harnesses run here, their readiness and models (A);
//! - `normalize`: events into entries, live blocks and states, pure (C);
//! - `writer`: entries into the store, a batch per tick (C);
//! - `timeline`: pages of a timeline from the store (C);
//! - `crate::hub::sessions`: each Session's feed and its subscribers,
//!   coalesced per frame and bounded (C).

mod actor;
mod harness;
mod harnesses;
mod normalize;
mod timeline;
mod writer;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::followup::Disposition;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::{HarnessSessionId, Lifecycle, SessionId, SessionRecord, WorkspaceId};
use ensemblr_harness::{SessionStart, SpawnSettings};
use ensemblr_protocol::{Failure, NewSession, Request, RequestId, Response, SessionState};
use tokio::sync::{mpsc, oneshot};
use tokio::task::AbortHandle;

use self::actor::Command;
use self::harnesses::Harnesses;
use self::writer::EntryWriter;
use crate::config::Config;
use crate::hub::sessions::{SessionFeed, deliver};
use crate::metrics::add;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;
use crate::state::{WorkspaceEntry, lock};
use crate::workspaces;

/// The Sessions this daemon runs.
#[derive(Debug)]
pub(crate) struct Sessions {
    /// The Harnesses it offers.
    harnesses: Harnesses,
    /// The Sessions with a Harness running, by id.
    running: Mutex<HashMap<SessionId, Running>>,
    /// Where entries wait for the store.
    writer: Arc<EntryWriter>,
}

/// A Session whose actor runs.
#[derive(Debug)]
struct Running {
    commands: mpsc::Sender<Command>,
    task: AbortHandle,
}

impl Sessions {
    /// None running; the fake offered if `config` turns it on.
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            harnesses: Harnesses::new(config),
            running: Mutex::default(),
            writer: Arc::new(EntryWriter::new()),
        }
    }

    fn commands(&self, session: SessionId) -> Option<mpsc::Sender<Command>> {
        lock(&self.running)
            .get(&session)
            .map(|running| running.commands.clone())
    }
}

/// Answers every Session request, the Harnesses' and models' and the two
/// Workspace requests phase 6 adds; `ops::handle` sends them here. Each
/// group goes to its own part, so no function grows past what rust-doctor
/// allows.
pub(crate) async fn handle(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::Metrics => Ok(Response::Metrics {
            metrics: shared.metrics.snapshot(),
        }),
        Request::ReadTimeline {
            session,
            before,
            limit,
        } => timeline::read(shared, session, before, limit).await,
        request @ (Request::ListHarnesses | Request::ProbeHarnesses | Request::ListModels) => {
            harness_requests(shared, request).await
        }
        request @ (Request::SetPermissionMode { .. } | Request::SetBranchName { .. }) => {
            workspace_requests(shared, request).await
        }
        request => session_requests(shared, request).await,
    }
}

/// `ListHarnesses`, `ProbeHarnesses` and `ListModels`.
async fn harness_requests(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    let harnesses = &shared.sessions.harnesses;
    match request {
        Request::ListHarnesses => Ok(Response::Harnesses {
            harnesses: harnesses.infos(),
        }),
        Request::ProbeHarnesses => {
            harnesses.probe(shared).await;
            Ok(Response::Harnesses {
                harnesses: harnesses.infos(),
            })
        }
        Request::ListModels => Ok(Response::Models {
            catalogue: harnesses.catalogue(),
        }),
        _ => Err(Failure::Unsupported),
    }
}

/// `SetPermissionMode` and `SetBranchName`.
///
/// Phase 6 step 0 answers `unsupported` for the mode; Builder B records
/// `PermissionModeChanged` and answers the Workspace.
async fn workspace_requests(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::SetBranchName { workspace, name } => {
            workspaces::set_branch_name(shared, workspace, name).await
        }
        _ => Err(Failure::Unsupported),
    }
}

/// The requests about one Session.
///
/// Phase 6 step 0 answers phase 5's three as phase 5 did, and
/// `unsupported` for the rest; Builder B implements them.
async fn session_requests(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::StartSession(new) => start(shared, new).await,
        Request::SendMessage { session, text, .. } => {
            ask(shared, session, |done| Command::Send { text, done }).await?;
            Ok(Response::Sent {
                disposition: Disposition::Start,
            })
        }
        Request::InterruptSession { session } => {
            ask(shared, session, |done| Command::Interrupt { done }).await
        }
        _ => Err(Failure::Unsupported),
    }
}

/// The Permission mode `entry`'s agents run in now, for its summary.
///
/// Phase 6 step 0 takes the Workspace's own, or Workspace trusted; Builder
/// B layers config.json under it (`ensemblr_core::permission::effective_mode`).
pub(crate) fn mode_of(shared: &Shared, entry: &WorkspaceEntry) -> PermissionMode {
    let _ = shared;
    entry.workspace.permission_mode.unwrap_or_default()
}

/// Opens a Session as `new` says, records it, and sends it its first
/// message → `SessionStarted`.
async fn start(shared: &Arc<Shared>, new: NewSession) -> Result<Response, Failure> {
    let NewSession {
        workspace,
        model,
        thinking,
        prompt,
    } = new;
    let choice = shared.sessions.harnesses.choose(
        model.as_deref(),
        thinking,
        &shared.state.user_config(),
    )?;
    let harness = choice.harness;
    let backend = shared
        .sessions
        .harnesses
        .backend(harness)
        .ok_or(Failure::HarnessUnavailable { harness })?;
    let worktree = worktree(shared, workspace)?;
    let id = SessionId::from_uuid(uuid::Uuid::now_v7());
    let own = HarnessSessionId::from_uuid(id.uuid());
    let record = SessionRecord {
        thinking: choice.thinking,
        harness_session: Some(own),
        ..SessionRecord::opened(harness, choice.model.clone())
    };
    let opened = WorkspaceEvent::SessionOpened {
        session: id,
        harness,
        model: record.model.clone(),
        thinking: record.thinking,
        harness_session: record.harness_session,
        branch_of: None,
    };
    workspaces::record(shared, workspace, &opened, |_| Ok(()))?;
    let hub = &shared.live.hub;
    let feed = Arc::new(SessionFeed::new(
        id,
        workspace,
        record,
        SessionState::Starting,
        false,
    ));
    hub.put_session(Arc::clone(&feed));
    let settings = SpawnSettings {
        model: choice.harness_model,
        effort: choice.thinking,
        ..SpawnSettings::new(worktree)
    };
    let start = SessionStart::New(own.to_base());
    let session = match backend.start(&settings, start).await {
        Ok(session) => session,
        Err(error) => {
            tracing::warn!(session = %id, harness = harness.word(), %error, "a Harness didn't start");
            feed.set_state(hub, SessionState::Idle);
            return Err(Failure::HarnessStartFailed { harness });
        }
    };
    let commands = actor::spawn(shared, id, session, Arc::clone(&feed));
    if let Some(text) = prompt {
        command(id, &commands, |done| Command::Send { text, done }).await?;
    }
    Ok(Response::SessionStarted {
        summary: feed.summary(),
    })
}

/// A live Workspace's worktree.
fn worktree(shared: &Shared, workspace: WorkspaceId) -> Result<PathBuf, Failure> {
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    if entry.workspace.lifecycle != Lifecycle::Live {
        return Err(Failure::NoLiveWorkspace);
    }
    Ok(entry.place.path.clone())
}

/// Gives a running Session the command `make` makes → `Done`.
async fn ask(
    shared: &Shared,
    session: SessionId,
    make: impl FnOnce(oneshot::Sender<Result<(), Failure>>) -> Command,
) -> Result<Response, Failure> {
    let Some(commands) = shared.sessions.commands(session) else {
        return Err(if shared.live.hub.session(session).is_some() {
            Failure::SessionNotRunning { session }
        } else {
            Failure::UnknownSession { session }
        });
    };
    command(session, &commands, make).await?;
    Ok(Response::Done)
}

/// Sends `commands` the command `make` makes, and waits for its answer.
async fn command(
    session: SessionId,
    commands: &mpsc::Sender<Command>,
    make: impl FnOnce(oneshot::Sender<Result<(), Failure>>) -> Command,
) -> Result<(), Failure> {
    let gone = Failure::SessionNotRunning { session };
    let (done, answer) = oneshot::channel();
    commands.send(make(done)).await.map_err(|_| gone.clone())?;
    answer.await.unwrap_or(Err(gone))
}

/// Opens a Session subscription → `SessionSubscribed`.
pub(crate) fn subscribe(
    shared: &Arc<Shared>,
    session: SessionId,
    subscriber: Subscriber,
) -> Result<Response, Failure> {
    let feed = shared
        .live
        .hub
        .session(session)
        .ok_or(Failure::UnknownSession { session })?;
    let (watcher, view) = feed.watch(subscriber);
    let daemon = Arc::downgrade(shared);
    tokio::spawn(deliver(watcher, feed, move || {
        if let Some(shared) = daemon.upgrade() {
            add(&shared.metrics.resyncs, 1);
        }
    }));
    Ok(Response::SessionSubscribed {
        view: Box::new(view),
    })
}

/// Ends the Session subscription `subscription` on `connection`. Whether
/// there was one.
pub(crate) fn unsubscribe(
    shared: &Shared,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    shared
        .live
        .hub
        .session_feeds()
        .iter()
        .any(|feed| feed.unwatch(|subscriber| subscriber.is(connection, subscription)))
}

/// Ends every Session subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Shared, connection: ConnectionId) {
    for feed in shared.live.hub.session_feeds() {
        feed.unwatch(|subscriber| subscriber.connection() == connection);
    }
}

/// Runs once the daemon's state is open: starts the store writer, probes
/// the Harnesses in the background, and tells the hub of every recorded
/// Session. None of those runs: they show as idle, and the next message
/// resumes one (spec 5).
pub(crate) fn started(shared: &Arc<Shared>) {
    let writer = Arc::clone(&shared.sessions.writer);
    tokio::spawn(writer::run(writer, Arc::downgrade(shared)));
    let probing = Arc::clone(shared);
    tokio::spawn(async move { probing.sessions.harnesses.probe(&probing).await });
    let recorded: Vec<_> = shared
        .state
        .records()
        .workspaces
        .values()
        .flat_map(|entry| {
            let workspace = entry.workspace.id;
            entry
                .workspace
                .sessions
                .iter()
                .map(move |(id, record)| (*id, workspace, record.clone()))
        })
        .collect();
    for (id, workspace, record) in recorded {
        let feed = SessionFeed::new(id, workspace, record, SessionState::Idle, true);
        shared.live.hub.put_session(Arc::new(feed));
    }
}

/// Logs that `workspace`'s running Sessions keep running through what is
/// done to it: phase 5 doesn't stop them.
pub(crate) fn keep_running(shared: &Shared, workspace: WorkspaceId) {
    let running: Vec<_> = lock(&shared.sessions.running).keys().copied().collect();
    let affected = running
        .into_iter()
        .filter_map(|session| shared.live.hub.session(session))
        .filter(|feed| feed.summary().workspace == workspace)
        .count();
    if affected > 0 {
        tracing::warn!(%workspace, sessions = affected, "the Workspace's Sessions keep running");
    }
}

/// Runs as the daemon stops: ends every Session's actor, then writes the
/// entries still waiting.
pub(crate) fn stopping(shared: &Shared) {
    let running = std::mem::take(&mut *lock(&shared.sessions.running));
    let count = running.len() as u64;
    for running in running.into_values() {
        running.task.abort();
    }
    shared
        .metrics
        .sessions
        .fetch_sub(count, std::sync::atomic::Ordering::Relaxed);
    shared.sessions.writer.flush(shared);
}
