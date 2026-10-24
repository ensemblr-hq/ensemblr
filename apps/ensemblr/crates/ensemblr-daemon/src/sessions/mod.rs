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
//! The layout phase 6 extends:
//!
//! - this file: [`Sessions`], the requests ([`handle`], [`subscribe`]) and
//!   the daemon's start and stop;
//! - `harness`: the enums over each Harness's backend and session;
//! - `actor`: one task per running Session;
//! - `normalize`: events into entries, live blocks and states, pure;
//! - `writer`: entries into the store, a batch per tick;
//! - `crate::hub::sessions`: each Session's feed and its subscribers,
//!   coalesced per frame and bounded.

mod actor;
mod harness;
mod normalize;
mod writer;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::session::resolve;
use ensemblr_core::{HarnessId, Lifecycle, SessionId, SessionRecord, WorkspaceId};
use ensemblr_fake_harness::FakeBackend;
use ensemblr_harness::{SessionStart, SpawnSettings};
use ensemblr_protocol::{Failure, Request, RequestId, Response, SessionState};
use tokio::sync::{mpsc, oneshot};
use tokio::task::AbortHandle;

use self::actor::Command;
use self::harness::HarnessBackend;
use self::writer::EntryWriter;
use crate::config::Config;
use crate::hub::sessions::{SessionFeed, deliver};
use crate::metrics::add;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;
use crate::state::lock;
use crate::workspaces;

/// The Sessions this daemon runs.
#[derive(Debug)]
pub(crate) struct Sessions {
    /// The Harnesses it offers.
    backends: Vec<HarnessBackend>,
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
        let fake = config
            .fake
            .clone()
            .map(|fake| HarnessBackend::Fake(FakeBackend::new(fake)));
        Self {
            backends: fake.into_iter().collect(),
            running: Mutex::default(),
            writer: Arc::new(EntryWriter::new()),
        }
    }

    fn backend(&self, harness: HarnessId) -> Option<&HarnessBackend> {
        self.backends
            .iter()
            .find(|backend| backend.harness() == harness)
    }

    fn commands(&self, session: SessionId) -> Option<mpsc::Sender<Command>> {
        lock(&self.running)
            .get(&session)
            .map(|running| running.commands.clone())
    }
}

/// Answers `StartSession`, `SendMessage`, `InterruptSession` and
/// `Metrics`; `ops::handle` sends them here.
pub(crate) async fn handle(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::StartSession {
            workspace,
            model,
            prompt,
        } => start(shared, workspace, model, prompt).await,
        Request::SendMessage { session, text } => {
            ask(shared, session, |done| Command::Send { text, done }).await
        }
        Request::InterruptSession { session } => {
            ask(shared, session, |done| Command::Interrupt { done }).await
        }
        Request::Metrics => Ok(Response::Metrics {
            metrics: shared.metrics.snapshot(),
        }),
        _ => Err(Failure::Unsupported),
    }
}

/// Opens a Session in `workspace` on the Harness `model` names, records
/// it, and sends it `prompt` → `SessionStarted`.
async fn start(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    model: String,
    prompt: String,
) -> Result<Response, Failure> {
    let (harness, script) = resolve(&model)
        .map(|(harness, script)| (harness, script.to_owned()))
        .ok_or_else(|| Failure::UnknownModel {
            model: model.clone(),
        })?;
    let backend = shared
        .sessions
        .backend(harness)
        .ok_or(Failure::HarnessUnavailable { harness })?;
    let worktree = worktree(shared, workspace)?;
    let id = SessionId::from_uuid(uuid::Uuid::now_v7());
    let record = SessionRecord {
        harness,
        model: Some(model),
    };
    let opened = WorkspaceEvent::SessionOpened {
        session: id,
        harness,
        model: record.model.clone(),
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
        model: Some(script),
        ..SpawnSettings::new(worktree)
    };
    let start = SessionStart::New(ensemblr_base::SessionId::from_uuid(id.uuid()));
    let session = match backend.start(&settings, start).await {
        Ok(session) => session,
        Err(error) => {
            tracing::warn!(session = %id, harness = harness.word(), %error, "a Harness didn't start");
            feed.set_state(hub, SessionState::Idle);
            return Err(Failure::HarnessStartFailed { harness });
        }
    };
    let commands = actor::spawn(shared, id, session, Arc::clone(&feed));
    command(id, &commands, |done| Command::Send { text: prompt, done }).await?;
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

/// Runs once the daemon's state is open: starts the store writer, and
/// tells the hub of every recorded Session. None of those runs: they show
/// as idle, and phase 6 resumes them.
pub(crate) fn started(shared: &Arc<Shared>) {
    let writer = Arc::clone(&shared.sessions.writer);
    tokio::spawn(writer::run(writer, Arc::downgrade(shared)));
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
