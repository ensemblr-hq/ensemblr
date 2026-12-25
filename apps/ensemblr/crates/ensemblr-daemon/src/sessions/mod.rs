//! Sessions: one Harness per running Session, its events turned into
//! timeline entries and live blocks, the entries batched into the store,
//! and both published to the Session's subscribers. Claude Code, Codex,
//! Pi and the fake are equal Harnesses (ADR 0110): nothing outside the
//! Harness enum knows which one runs.
//!
//! The daemon picks the Harness from the model id (ADR 0110). A Session is
//! pinned to it for life; its records (name, model, level, read marker,
//! the Harness's conversation id) are `ensemblr/workspace` events, and
//! whether it runs is this Machine's (phase 6 Q3). After a restart a
//! recorded Session shows idle and its queue held; the next message starts
//! its Harness again, resumed (spec 5).
//!
//! The layout (the phase 6 contracts say which Builder owns each file):
//!
//! - this file: [`Sessions`], the requests ([`handle`] and its parts,
//!   [`subscribe`]), the daemon's start and stop, [`mode_of`] (B);
//! - `open`: opening a Session, sending it a message, starting a recorded
//!   one again (B); `edit`: the requests that change its record (B);
//!   `branch`: Session branches (B); `naming`: names from the first
//!   message (B);
//! - `actor`: one task per running Session (B), with `approvals`, how it
//!   answers permission requests and Questions, and `followup`, its queue;
//!   `launch`: what its Harness starts with (B);
//! - `harness`: the enums over each Harness's backend and session (A);
//! - `harnesses`: which Harnesses run here, their readiness and models (A);
//! - `normalize`: events into entries, live blocks and states, pure (C);
//! - `writer`: entries into the store, a batch per tick (C);
//! - `timeline`: pages of a timeline from the store (C; phase 8 pages
//!   after a point too);
//! - `tabs`: the chat tabs' order, `MoveSession` (phase 8, A);
//! - `modes`: Plan Mode and AFK, and each turn's preamble (phase 11, B);
//!   `gate`: the gate on every tool call (phase 11, B); `notes`: what
//!   checkpoints and linked directories ask of a Session, a stop and a
//!   notice (phase 11, C);
//! - `crate::hub::sessions`: each Session's feed and its subscribers,
//!   coalesced per frame and bounded (C).

mod actor;
mod approvals;
mod branch;
pub(crate) mod child_notes;
mod edit;
mod followup;
pub(crate) use followup::recover_queues;
mod gate;
mod harness;
mod harnesses;
pub(crate) mod launch;
pub(crate) mod modes;
mod naming;
mod normalize;
mod notes;
mod open;
mod prompts;
pub(crate) mod tabs;
mod timeline;
mod titles;
mod writer;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::permission::{PermissionMode, effective_mode};
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_core::{ProjectId, SessionId, SessionRecord, WorkspaceId};
use ensemblr_protocol::{Failure, Request, RequestId, Response, SessionState};
use rusqlite::OptionalExtension as _;
use tokio::sync::{mpsc, oneshot};
use tokio::task::AbortHandle;

pub(crate) use self::approvals::{Answered, Asked, ask, confirming};
pub(crate) use self::edit::close_when_idle;
pub(crate) use self::harnesses::Choice;
pub(crate) use self::notes::{flush_timeline, note, stop};
use self::open::send;
pub(crate) use self::open::{Opened, check_agent_message, open, send_agent};

pub(crate) use self::actor::{
    Command,
    continue_at::{CONTINUE_MARGIN, set as continue_at_reset},
    ending::restart as restart_harness,
};
use self::harnesses::Harnesses;
use self::writer::EntryWriter;
use crate::config::Config;
use crate::hub::sessions::{SessionFeed, deliver};
use crate::metrics::add;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;
use crate::state::{Records, WorkspaceEntry, lock};
use crate::workspaces;

/// The Sessions this daemon runs.
#[derive(Debug)]
pub(crate) struct Sessions {
    /// The Harnesses it offers, and their models.
    pub(crate) harnesses: Harnesses,
    /// The Sessions with a Harness running, by id.
    running: Mutex<HashMap<SessionId, Running>>,
    /// Continue at reset eligibility and armed timers, for this daemon run.
    resets: actor::continue_at::Resets,
    /// Where entries wait for the store.
    writer: Arc<EntryWriter>,
    /// Where each Session's timeline ends while its Harness doesn't run.
    positions: Mutex<HashMap<SessionId, Position>>,
    /// Whether each Session said its Connectors are down, once known: read
    /// from the store at its first Harness run in this daemon, and set when
    /// its actor records the notice.
    connectors_said: Mutex<HashMap<SessionId, bool>>,
    /// Each Project's checkout, which config.json's rules match, so a
    /// Workspace's summary finds its mode without the records' lock.
    projects: Mutex<HashMap<ProjectId, PathBuf>>,
    /// Each Session's start lock, held while its Harness starts again;
    /// only the ones held or waited on stay.
    start_locks: Mutex<HashMap<SessionId, Arc<tokio::sync::Mutex<()>>>>,
    /// Tab rank writes and feed publication, serialized per Workspace.
    tab_order_locks: Mutex<HashMap<WorkspaceId, Arc<tokio::sync::Mutex<()>>>>,
    /// What each root's brief said about Child worktrees (ADR 0206).
    pub(crate) child_notes: child_notes::ChildNotes,
}

/// A Session whose actor runs.
#[derive(Debug)]
struct Running {
    commands: mpsc::Sender<Command>,
    task: AbortHandle,
}

/// Where a Session's timeline ends: its last entry, and its last turn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Position {
    /// The last entry's place; 0 for none.
    pub(crate) seq: u64,
    /// The last turn; 0 for none.
    pub(crate) turn: u32,
}

impl Sessions {
    /// None running; the fake offered if `config` turns it on.
    pub(crate) fn new(config: &Config) -> Self {
        Self {
            harnesses: Harnesses::new(config),
            running: Mutex::default(),
            resets: Mutex::default(),
            writer: Arc::new(EntryWriter::new()),
            positions: Mutex::default(),
            connectors_said: Mutex::default(),
            projects: Mutex::default(),
            start_locks: Mutex::default(),
            tab_order_locks: Mutex::default(),
            child_notes: child_notes::ChildNotes::default(),
        }
    }

    /// Waits for the tab-order lock of `workspace` before taking any
    /// Workspace operation lock needed to record a new Session.
    pub(crate) async fn tab_order(
        &self,
        workspace: WorkspaceId,
    ) -> tokio::sync::OwnedMutexGuard<()> {
        let order = {
            let mut locks = lock(&self.tab_order_locks);
            locks.retain(|_, order| Arc::strong_count(order) > 1);
            Arc::clone(locks.entry(workspace).or_default())
        };
        order.lock_owned().await
    }

    /// Waits for `session`'s start lock: while it is held, no other start
    /// of that Session begins, so two messages never start two Harnesses.
    /// Other Sessions' starts don't wait on it.
    pub(crate) async fn reopening(&self, session: SessionId) -> tokio::sync::OwnedMutexGuard<()> {
        let one = {
            let mut locks = lock(&self.start_locks);
            // A lock only the map holds has no holder and no waiter.
            locks.retain(|_, one| Arc::strong_count(one) > 1);
            Arc::clone(locks.entry(session).or_default())
        };
        one.lock_owned().await
    }

    /// Where a running Session's commands go; `None` while its Harness
    /// doesn't run.
    pub(crate) fn commands(&self, session: SessionId) -> Option<mpsc::Sender<Command>> {
        lock(&self.running)
            .get(&session)
            .map(|running| running.commands.clone())
    }

    /// Where `session`'s timeline ended when its actor last stopped, or as
    /// the store had it at start.
    fn position(&self, session: SessionId) -> Position {
        lock(&self.positions)
            .get(&session)
            .copied()
            .unwrap_or_default()
    }

    /// `session`'s actor ended at `position`: it isn't running any more. An
    /// actor another one has replaced in `running` leaves what is the new
    /// one's alone.
    fn ended(&self, session: SessionId, position: Position, shared: &Shared) {
        let own = tokio::task::try_id();
        let replaced = lock(&self.running)
            .get(&session)
            .is_some_and(|running| own.is_some_and(|id| running.task.id() != id));
        if replaced {
            return;
        }
        lock(&self.positions).insert(session, position);
        crate::control::process_ended(shared, session);
        if lock(&self.running).remove(&session).is_some() {
            shared
                .metrics
                .sessions
                .fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// The checkout of `entry`'s Project: as the daemon started, or read
    /// from the worktree's `.git` the first time a new Project's Workspace
    /// is asked about.
    fn project_path(&self, entry: &WorkspaceEntry) -> Option<PathBuf> {
        let project = entry.workspace.project;
        if let Some(path) = lock(&self.projects).get(&project) {
            return Some(path.clone());
        }
        let path = checkout_of(&entry.place.path)?;
        lock(&self.projects).insert(project, path.clone());
        Some(path)
    }
}

/// The main checkout a linked worktree at `worktree` belongs to, from its
/// `.git` file: `gitdir: <checkout>/.git/worktrees/<name>`.
fn checkout_of(worktree: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(worktree.join(".git")).ok()?;
    let git_dir = worktree.join(text.trim().strip_prefix("gitdir:")?.trim());
    let dot_git = git_dir.parent()?.parent()?;
    if dot_git.file_name()? != ".git" {
        return None;
    }
    dot_git.parent().map(Path::to_path_buf)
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
            after,
            limit,
        } => timeline::read(shared, session, timeline::Page::of(before, after)?, limit).await,
        Request::ReadPrompts { session } => prompts::read(shared, session).await,
        Request::ChatTab(request) => crate::chat_tab::handle(shared, request).await,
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
async fn workspace_requests(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::SetBranchName { workspace, name } => {
            workspaces::set_branch_name(shared, workspace, name).await
        }
        Request::SetPermissionMode { workspace, mode } => {
            set_permission_mode(shared, workspace, mode)
        }
        _ => Err(Failure::Unsupported),
    }
}

/// `SetPermissionMode`: the Workspace's own mode, or with `None` back to
/// config.json's → `Workspace`. Nothing restarts: the next request a
/// Harness sends is decided by the new mode.
fn set_permission_mode(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    mode: Option<PermissionMode>,
) -> Result<Response, Failure> {
    let current = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.permission_mode)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    if current != mode {
        let event = WorkspaceEvent::PermissionModeChanged { mode };
        workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    }
    workspaces::answer(shared, workspace, Vec::new())
}

/// The requests about one Session.
async fn session_requests(shared: &Arc<Shared>, request: Request) -> Result<Response, Failure> {
    match request {
        Request::StartSession(new) => open::start(shared, new).await,
        Request::SendMessage {
            session,
            message,
            how,
            prompt_id,
        } => send(shared, session, message, (how, prompt_id)).await,
        Request::InterruptSession { session } => edit::interrupt(shared, session).await,
        Request::CloseSession { session } => edit::close(shared, session).await,
        Request::ReopenSession { session } => edit::reopen(shared, session).await,
        Request::BranchSession { session, at, id } => branch::branch(shared, session, at, id).await,
        Request::SetSessionModel { session, model } => {
            edit::set_model(shared, session, model).await
        }
        Request::SetSessionThinking { session, thinking } => {
            edit::set_thinking(shared, session, thinking).await
        }
        Request::PromoteSession { session } => edit::promote(shared, session).await,
        Request::RenameSession { session, name } => edit::rename(shared, session, &name),
        Request::MarkRead { session } => edit::mark_read(shared, session).await,
        Request::AnswerApproval {
            session,
            request,
            answer,
        } => {
            answer_prompt(shared, session, &request, |done| Command::Approval {
                request: request.clone(),
                answer,
                done,
            })
            .await
        }
        Request::AnswerQuestion {
            session,
            request,
            answer,
        } => {
            answer_prompt(shared, session, &request, |done| Command::Question {
                request: request.clone(),
                answer,
                done,
            })
            .await
        }
        Request::EditQueue {
            session,
            queue,
            prompt_ids,
            base,
        } => followup::edit(
            shared,
            session,
            (queue.as_slice(), prompt_ids.as_slice()),
            base.as_deref(),
        ),
        Request::ResumeQueue { session } => followup::resume(shared, session).await,
        Request::SendQueued { session, prompt_id } => {
            followup::send_now(shared, session, prompt_id).await
        }
        request => activity_requests(shared, request).await,
    }
}

/// Dispatches a background or goal request to its running Session.
async fn activity_requests(shared: &Shared, request: Request) -> Result<Response, Failure> {
    match request {
        Request::StopBackground { session, task, run } => {
            let commands = activity_target(shared, session)?;
            command(session, &commands, |done| {
                Command::Activity(actor::activity::ActivityCommand::Stop { task, run, done })
            })
            .await?;
            Ok(Response::Done)
        }
        Request::ReadBackgroundOutput { session, task, run } => {
            let commands = activity_target(shared, session)?;
            command(session, &commands, |done| {
                Command::Activity(actor::activity::ActivityCommand::Output { task, run, done })
            })
            .await
            .map(Response::BackgroundOutput)
        }
        Request::ChangeGoal { session, change } => {
            let commands = activity_target(shared, session)?;
            command(session, &commands, |done| {
                Command::Activity(actor::activity::ActivityCommand::Goal { change, done })
            })
            .await?;
            Ok(Response::Done)
        }
        _ => Err(Failure::Unsupported),
    }
}

/// Gets `session`'s live command channel for activity operations, which
/// never start a Harness to act on an old registry.
fn activity_target(shared: &Shared, session: SessionId) -> Result<mpsc::Sender<Command>, Failure> {
    if let Some(commands) = shared.sessions.commands(session) {
        return Ok(commands);
    }
    recorded(shared, session)?;
    Err(Failure::SessionNotRunning { session })
}

/// Gives a running Session the answer `make` makes → `Done`. Nothing waits
/// in a Session whose Harness doesn't run.
async fn answer_prompt(
    shared: &Shared,
    session: SessionId,
    request: &str,
    make: impl FnOnce(oneshot::Sender<Result<(), Failure>>) -> Command,
) -> Result<Response, Failure> {
    let Some(commands) = shared.sessions.commands(session) else {
        recorded(shared, session)?;
        return Err(Failure::UnknownPrompt {
            request: request.to_owned(),
        });
    };
    command(session, &commands, make).await?;
    Ok(Response::Done)
}

/// Sends `commands` the command `make` makes, and waits for its answer.
async fn command<T>(
    session: SessionId,
    commands: &mpsc::Sender<Command>,
    make: impl FnOnce(oneshot::Sender<Result<T, Failure>>) -> Command,
) -> Result<T, Failure> {
    let gone = Failure::SessionNotRunning { session };
    let (done, answer) = oneshot::channel();
    commands.send(make(done)).await.map_err(|_| gone.clone())?;
    answer.await.unwrap_or(Err(gone))
}

/// `session`'s Workspace and record.
pub(crate) fn recorded(
    shared: &Shared,
    session: SessionId,
) -> Result<(WorkspaceId, SessionRecord), Failure> {
    shared
        .state
        .records()
        .session(session)
        .map(|(entry, record)| (entry.workspace.id, record.clone()))
        .ok_or(Failure::UnknownSession { session })
}

/// The feed of `session`, which must be recorded and not closed.
fn open_feed(shared: &Shared, session: SessionId) -> Result<Arc<SessionFeed>, Failure> {
    let (_, record) = recorded(shared, session)?;
    if record.closed {
        return Err(Failure::SessionClosed { session });
    }
    shared
        .live
        .hub
        .session(session)
        .ok_or(Failure::UnknownSession { session })
}

/// The Permission mode `entry`'s agents run in now: its own, else the
/// user's personal one for its Project (phase 15), else config.json's
/// layers for it (`effective_mode`). Called with the records' lock held,
/// as `records`, so it never takes it.
pub(crate) fn mode_of(
    shared: &Shared,
    records: &Records,
    entry: &WorkspaceEntry,
) -> PermissionMode {
    let project = shared.sessions.project_path(entry);
    let personal = records
        .projects
        .get(&entry.workspace.project)
        .and_then(|project| project.personal.permission_mode);
    effective_mode(
        entry.workspace.permission_mode.or(personal),
        &shared.state.user_config(),
        project.as_deref().unwrap_or_else(|| Path::new("")),
    )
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
/// the Harnesses in the background, and tells the hub
/// of every recorded Session. None of those runs: they show as idle, and
/// the next message resumes one (spec 5).
pub(crate) fn started(shared: &Arc<Shared>) {
    let writer = Arc::clone(&shared.sessions.writer);
    tokio::spawn(writer::run(writer, Arc::downgrade(shared)));
    let probing = Arc::clone(shared);
    tokio::spawn(async move { probing.sessions.harnesses.probe(&probing).await });
    let (recorded, projects) = {
        let records = shared.state.records();
        let projects: HashMap<_, _> = records
            .projects
            .iter()
            .map(|(id, entry)| (*id, entry.place.path.clone()))
            .collect();
        let recorded: Vec<_> = records
            .workspaces
            .values()
            .flat_map(|entry| &entry.workspace.sessions)
            .map(|(id, record)| (*id, record.clone()))
            .collect();
        (recorded, projects)
    };
    lock(&shared.sessions.projects).extend(projects);
    for (id, record) in recorded {
        register(shared, id, &record);
    }
}

/// Takes in the Sessions of `workspace` as a Move brought them in: a feed
/// for each one the hub doesn't know yet, and for every one with no Harness
/// running here, its timeline's end as the store has it now, after the
/// imported rows, so the next turn continues after them rather than writing
/// over them from the start. A feed kept here since the Workspace moved away
/// already follows the record ([`follow`]); it gets its unread count and comes
/// to rest, whatever it was when it left. It forgets whether such a Session
/// said its Connectors are down: the imported rows may say so, and its next
/// run reads the store again.
pub(crate) fn imported(shared: &Shared, workspace: WorkspaceId) {
    let recorded: Vec<(SessionId, SessionRecord)> = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| {
            let sessions = &entry.workspace.sessions;
            sessions
                .iter()
                .map(|(id, record)| (*id, record.clone()))
                .collect()
        })
        .unwrap_or_default();
    for (id, record) in recorded {
        if shared.sessions.commands(id).is_some() {
            continue;
        }
        lock(&shared.sessions.connectors_said).remove(&id);
        if let Some(feed) = shared.live.hub.session(id) {
            let hub = &shared.live.hub;
            let position = timeline_end(shared, id);
            let unread = unread_at(shared, id, &position, record.read_through.0);
            feed.update_summary(hub, |summary| summary.unread = unread);
            feed.set_state(hub, resting(&record));
            lock(&shared.sessions.positions).insert(id, position);
        } else {
            register(shared, id, &record);
        }
    }
}

/// Whether `record`'s plan waits for the user.
pub(crate) fn plan_pending(record: &SessionRecord) -> bool {
    record
        .plan
        .as_ref()
        .is_some_and(|plan| plan.state == ensemblr_core::plan::PlanState::Pending)
}

/// `session`'s record is `record` now: its feed, the gate's facts, its plan's
/// submissions and the sleep inhibitor follow it. Called with
/// [`State::recording`](crate::state::State::recording) held; doing it twice
/// changes nothing. A Session with no feed yet gets one from [`opened`].
pub(crate) fn follow(shared: &Shared, session: SessionId, record: &SessionRecord) {
    let hub = &shared.live.hub;
    if let Some(feed) = hub.session(session) {
        feed.follow(hub, record);
    }
    let pending = plan_pending(record);
    shared.agent.modes.change(session, |facts| {
        facts.modes = record.modes;
        facts.plan_pending = pending;
    });
    if !pending {
        shared.agent.plans.settled(session);
    }
    crate::power::update(shared);
}

/// Puts the feed of `session`, just recorded, in the hub in `state`;
/// `earlier` as [`SessionFeed::new`] has it. The record is read under
/// `recording`, so no change falls between it and the feed.
///
/// # Errors
///
/// `unknown_session`.
pub(super) fn opened(
    shared: &Shared,
    session: SessionId,
    state: SessionState,
    earlier: bool,
) -> Result<Arc<SessionFeed>, Failure> {
    let _recording = shared.state.recording();
    let (workspace, record, mode) = {
        let records = shared.state.records();
        let (entry, record) = records
            .session(session)
            .ok_or(Failure::UnknownSession { session })?;
        (
            entry.workspace.id,
            record.clone(),
            mode_of(shared, &records, entry),
        )
    };
    let feed = Arc::new(SessionFeed::new(session, workspace, record, state, earlier));
    feed.set_mode(mode);
    shared.live.hub.put_session(Arc::clone(&feed));
    Ok(feed)
}

/// The state an open Session with no turn running shows, from its
/// `record`: `AwaitingPlanReview` while its plan waits, so the review bar
/// and the refusal of `check_send` agree, else `Idle`.
pub(crate) fn at_rest(record: &SessionRecord) -> SessionState {
    if plan_pending(record) {
        SessionState::AwaitingPlanReview
    } else {
        SessionState::Idle
    }
}

/// [`at_rest`] for `session` as its record stands now: `Idle` for one that
/// isn't recorded.
pub(crate) fn at_rest_now(shared: &Shared, session: SessionId) -> SessionState {
    recorded(shared, session).map_or(SessionState::Idle, |(_, record)| at_rest(&record))
}

/// The state a recorded Session with no Harness running here shows:
/// `Closed` when it is, else [`at_rest`].
fn resting(record: &SessionRecord) -> SessionState {
    if record.closed {
        SessionState::Closed
    } else {
        at_rest(record)
    }
}

/// Tells the hub of the recorded Session `id`, at rest (or closed) as
/// `record` says, and keeps where its timeline ends for its next turn.
fn register(shared: &Shared, id: SessionId, record: &SessionRecord) {
    let position = timeline_end(shared, id);
    let unread = unread_at(shared, id, &position, record.read_through.0);
    let Ok(feed) = opened(shared, id, resting(record), true) else {
        return;
    };
    feed.update_summary(&shared.live.hub, |summary| summary.unread = unread);
    if let Err(error) = followup::name_legacy(shared, id) {
        tracing::warn!(session = %id, %error, "couldn't name old queued prompts");
    }
    followup::publish(shared, &feed);
    lock(&shared.sessions.positions).insert(id, position);
}

/// What `session`, whose timeline ends at `position`, has unread after
/// `through`: the store is read only when something came after it.
fn unread_at(shared: &Shared, session: SessionId, position: &Position, through: u64) -> u32 {
    if position.seq > through {
        unread(shared, session, through)
    } else {
        0
    }
}

/// What `session` has unread after `through` as the daemon starts: 1 when
/// an entry after it isn't the user's own prompt, else 0. Counting them all
/// read every unread entry of every Session, so the start grew with the
/// store; the clients show only whether something is unread.
fn unread(shared: &Shared, session: SessionId, through: u64) -> u32 {
    let found = shared.state.store().read(|sql| {
        let found: bool = sql
            .prepare_cached(
                "SELECT EXISTS (SELECT 1 FROM timeline \
                 WHERE session = ?1 AND seq > ?2 AND kind <> 'user_prompt')",
            )?
            .query_row(
                rusqlite::params![
                    session.to_string(),
                    i64::try_from(through).unwrap_or(i64::MAX)
                ],
                |row| row.get(0),
            )?;
        Ok(found)
    });
    u32::from(found.unwrap_or_default())
}

/// Where `session`'s timeline ends in the store: its last row, found by
/// the primary key, so the start reads one row per Session however long
/// the timelines are. A turn never goes down as `seq` goes up, so that
/// row's turn is the last.
pub(crate) fn timeline_end(shared: &Shared, session: SessionId) -> Position {
    let read = shared.state.store().read(|sql| {
        let last: Option<(i64, u32)> = sql
            .prepare_cached(
                "SELECT seq, turn FROM timeline WHERE session = ?1 ORDER BY seq DESC LIMIT 1",
            )?
            .query_row([session.to_string()], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        Ok(last)
    });
    match read {
        Ok(last) => last
            .and_then(|(seq, turn)| {
                Some(Position {
                    seq: u64::try_from(seq).ok()?,
                    turn,
                })
            })
            .unwrap_or_default(),
        Err(error) => {
            tracing::warn!(%error, %session, "couldn't read where a timeline ends");
            Position::default()
        }
    }
}

/// Whether the Session `spawn` starts a Harness run of said its Connectors
/// are down in an earlier run: a Session says so once, so this run says
/// nothing of them. A Session with no timeline yet said nothing; any other
/// reads the store at its first run in this daemon, and the daemon keeps
/// the answer, so a run that ends and starts again within the writer's
/// tick finds its own notice.
pub(crate) fn connectors_said(shared: &Shared, spawn: &actor::Spawn) -> bool {
    if spawn.position.seq == 0 {
        return false;
    }
    if let Some(said) = lock(&shared.sessions.connectors_said).get(&spawn.id) {
        return *said;
    }
    let said = timeline_says_connectors_down(shared, spawn.id);
    *lock(&shared.sessions.connectors_said)
        .entry(spawn.id)
        .or_insert(said)
}

/// Whether `session`'s timeline records `kind`: a sub-agent's Session,
/// whose `feed` says its depth, drops a notice of a problem that didn't
/// stop its turn (`normalize::quiet_below_root`). A Connector down notice
/// it records marks the Session's Connectors said, for its next run.
pub(crate) fn records(
    shared: &Shared,
    session: SessionId,
    feed: &SessionFeed,
    kind: &EntryKind,
) -> bool {
    if !normalize::quiet_below_root(kind) {
        return true;
    }
    if feed.summary().depth > 0 {
        return false;
    }
    if let EntryKind::Notice {
        notice: SessionNotice::ConnectorDown { .. },
        ..
    } = kind
    {
        lock(&shared.sessions.connectors_said).insert(session, true);
    }
    true
}

/// Whether `session`'s timeline in the store holds a Connector down
/// notice. A read that fails says no, and the notice shows again rather
/// than never.
///
/// The read walks the Session's rows, since no index holds notices: once
/// per Session a daemon runs, a few milliseconds on a long timeline. An
/// index would add a migration, and an older Ensemblr refuses a newer
/// store.
fn timeline_says_connectors_down(shared: &Shared, session: SessionId) -> bool {
    let read = shared.state.store().read(|sql| {
        let said = sql
            .prepare_cached(
                "SELECT EXISTS (SELECT 1 FROM timeline WHERE session = ?1 AND kind = 'notice'
                   AND json_extract(body, '$.kind.notice.code') = 'connector_down')",
            )?
            .query_row([session.to_string()], |row| row.get(0))?;
        Ok(said)
    });
    read.unwrap_or_else(|error| {
        tracing::warn!(%error, %session, "couldn't read whether a Session's Connectors were said down");
        false
    })
}

/// The sub-agents `parent` spawned (phase 12): the Sessions whose
/// recorded lineage names it as their parent and which it opened as
/// children, not peers or reviews, closed ones included.
pub(crate) fn children(records: &Records, parent: SessionId) -> Vec<SessionId> {
    records
        .workspaces
        .values()
        .flat_map(|entry| entry.workspace.sessions.iter())
        .filter(|(_, record)| {
            record.lineage.parent == Some(parent)
                && record.lineage.spawn == Some(ensemblr_core::control::SpawnKind::Child)
        })
        .map(|(id, _)| *id)
        .collect()
}

/// Every sub-agent below `session`, from persisted lineage: its children,
/// theirs, and so on, each once.
pub(crate) fn descendants(shared: &Shared, session: SessionId) -> Vec<SessionId> {
    let records = shared.state.records();
    let mut found: Vec<SessionId> = Vec::new();
    let mut next = vec![session];
    while let Some(parent) = next.pop() {
        for child in children(&records, parent) {
            if child != session && !found.contains(&child) {
                found.push(child);
                next.push(child);
            }
        }
    }
    found
}

/// How long archiving or deleting waits for one Session's Harness to stop.
const STOP_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Stops the Harness of each of `workspace`'s running Sessions without
/// closing them (ADR 0154): no agent writes into a worktree that is going.
/// Their next message, once the Workspace is restored, resumes them.
pub(crate) async fn stop_workspace(shared: &Shared, workspace: WorkspaceId) {
    let sessions: Vec<SessionId> = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.sessions.keys().copied().collect())
        .unwrap_or_default();
    for session in sessions {
        if tokio::time::timeout(STOP_WAIT, stop(shared, session))
            .await
            .is_err()
        {
            tracing::warn!(%workspace, %session, "a Session's Harness didn't stop in time");
        }
    }
}

/// Queues `row` for the writer, as an actor does.
#[cfg(test)]
pub(crate) async fn queue_timeline(shared: &Shared, row: crate::store::TimelineRow) {
    shared.sessions.writer.push(row).await;
}

/// How many timeline entries wait to be written.
pub(crate) fn timeline_waiting(shared: &Shared) -> usize {
    shared.sessions.writer.waiting()
}

/// Runs as the daemon stops: ends every Session's actor, then writes the
/// entries still waiting.
pub(crate) fn stopping(shared: &Shared) {
    lock(&shared.sessions.resets).clear();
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

#[cfg(test)]
mod tests {
    use std::fs;

    use super::checkout_of;

    #[test]
    fn a_worktree_names_its_checkout_in_its_git_file() {
        let dir = tempfile::tempdir().unwrap();
        let worktree = dir.path().join("ws");
        fs::create_dir_all(&worktree).unwrap();
        fs::write(
            worktree.join(".git"),
            "gitdir: /repos/api/.git/worktrees/ws\n",
        )
        .unwrap();

        assert_eq!(
            checkout_of(&worktree),
            Some(std::path::PathBuf::from("/repos/api"))
        );
        fs::write(worktree.join(".git"), "gitdir: /elsewhere/x\n").unwrap();
        assert_eq!(checkout_of(&worktree), None);
        assert_eq!(checkout_of(&dir.path().join("none")), None);
    }

    #[tokio::test]
    async fn a_start_waits_only_for_another_start_of_its_own_session() {
        use std::time::Duration;

        use ensemblr_core::paths::Places;
        use tokio::time::timeout;

        let config = crate::config::Config {
            harnesses: false,
            ..crate::config::Config::new(Places::under(std::path::Path::new("/nowhere")))
                .without_file_watching()
        };
        let sessions = super::Sessions::new(&config);
        let id = |n: u8| -> ensemblr_core::SessionId {
            format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
                .parse()
                .unwrap()
        };
        let soon = Duration::from_millis(200);

        let held = sessions.reopening(id(1)).await;
        let other = timeout(soon, sessions.reopening(id(2))).await;
        let same = timeout(Duration::from_millis(20), sessions.reopening(id(1))).await;

        assert!(other.is_ok(), "another Session's start waited");
        assert!(same.is_err(), "a second start of one Session didn't wait");
        drop((held, other));
        assert!(timeout(soon, sessions.reopening(id(1))).await.is_ok());
        assert!(super::lock(&sessions.start_locks).len() <= 1);
    }
}
