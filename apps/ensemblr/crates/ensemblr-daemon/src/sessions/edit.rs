//! The requests that change a Session's record or stop it: stop the turn,
//! close, reopen, move to another model or thinking level, promote a
//! sub-agent, rename, mark read. Each
//! records its event and puts the change in the Session's summary; a
//! running Session's Harness is told through its actor.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_base::ThinkingLevel;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{Failure, Response, SessionState};
use tokio::sync::oneshot;
use tokio::task::JoinSet;

use super::actor::Command;
use super::followup;
use crate::shared::Shared;
use crate::workspaces;

/// `InterruptSession`: stops the turn and holds the queue. A Session that
/// isn't running has no turn to stop. Every sub-agent below it, from
/// persisted lineage, is stopped too (phase 12's §3.6), all at once, so one
/// that is slow to answer holds none of the others up.
///
/// # Errors
///
/// What stopping `session` fails with, or else the first failure among its
/// sub-agents.
pub(super) async fn interrupt(
    shared: &Arc<Shared>,
    session: SessionId,
) -> Result<Response, Failure> {
    let mut children = JoinSet::new();
    for child in super::descendants(shared, session) {
        let shared = Arc::clone(shared);
        children.spawn(async move { (child, stop_turn(&shared, child, false).await) });
    }
    let stopped = stop_turn(shared, session, true).await;
    let mut below = Ok(Response::Done);
    for (child, result) in children.join_all().await {
        if let Err(failure) = result {
            tracing::warn!(%session, %child, ?failure, "couldn't stop a sub-agent of a stopped Session");
            below = below.and(Err(failure));
        }
    }
    stopped.and(below)
}

/// Stops `session`'s turn and holds its queue. One that isn't running has
/// its queue held only when `park_idle` says so.
///
/// The start lock orders this after a first message on its way: without it a
/// Stop could reach the actor, or find none, before the message did.
async fn stop_turn(
    shared: &Arc<Shared>,
    session: SessionId,
    park_idle: bool,
) -> Result<(), Failure> {
    let one = shared.sessions.reopening(session).await;
    let Some(commands) = shared.sessions.commands(session) else {
        if park_idle {
            let feed = super::open_feed(shared, session)?;
            followup::set_parked(shared, Some(session), true)?;
            followup::publish(shared, &feed);
        }
        return Ok(());
    };
    let gone = Failure::SessionNotRunning { session };
    let (done, answer) = oneshot::channel();
    commands
        .send(Command::Interrupt { done })
        .await
        .map_err(|_| gone.clone())?;
    drop(one);
    answer.await.unwrap_or(Err(gone))
}

/// Closes `session` for the control layer's `close_tab` (phase 12 Q18):
/// its tab goes at once, recorded closed with its queue dropped, but a
/// turn that runs finishes, and its Harness stops when it is idle. Whether
/// it was closed already.
///
/// # Errors
///
/// `unknown_session`, or what recording fails with.
pub(crate) async fn close_when_idle(
    shared: &Arc<Shared>,
    session: SessionId,
) -> Result<bool, Failure> {
    let _one = shared.sessions.reopening(session).await;
    let (workspace, record) = super::recorded(shared, session)?;
    if record.closed {
        return Ok(true);
    }
    super::actor::continue_at::forget_reset(shared, session);
    if let Some(commands) = shared.sessions.commands(session) {
        let (done, told) = oneshot::channel();
        if commands.send(Command::CloseWhenIdle { done }).await.is_ok() {
            let _closed_now = told.await;
        }
    } else {
        crate::compute_queue::session_ended(shared, session);
    }
    record_closed(shared, workspace, session)?;
    followup::clear(shared, session)?;
    if let Some(feed) = shared.live.hub.session(session) {
        followup::publish(shared, &feed);
    }
    Ok(false)
}

/// `CloseSession`: stops the Harness, records the Session closed, and
/// drops its queue → `Closed` with how many messages went. Closing a
/// closed Session drops nothing.
pub(super) async fn close(shared: &Arc<Shared>, session: SessionId) -> Result<Response, Failure> {
    let _one = shared.sessions.reopening(session).await;
    let (workspace, record) = super::recorded(shared, session)?;
    if record.closed {
        return Ok(Response::Closed { dropped: 0 });
    }
    super::actor::continue_at::forget_reset(shared, session);
    if let Some(commands) = shared.sessions.commands(session) {
        let (done, stopped) = oneshot::channel();
        if commands.send(Command::Close { done }).await.is_ok() {
            let _ended = stopped.await;
        }
    }
    record_closed(shared, workspace, session)?;
    crate::compute_queue::session_ended(shared, session);
    let dropped = followup::clear(shared, session)?;
    if let Some(feed) = shared.live.hub.session(session) {
        followup::publish(shared, &feed);
    }
    Ok(Response::Closed { dropped })
}

/// Records `session` closed now, and shows it closed, with the time, in
/// its summary.
fn record_closed(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
) -> Result<(), Failure> {
    let at = chrono::Utc::now().timestamp_millis();
    let event = WorkspaceEvent::SessionClosed {
        session,
        at: Some(at),
    };
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    super::actor::continue_at::forget_reset(shared, session);
    if let Some(feed) = shared.live.hub.session(session) {
        feed.update_summary(&shared.live.hub, |summary| {
            summary.state = SessionState::Closed;
            summary.closed_at = Some(at);
        });
    }
    Ok(())
}

/// `ReopenSession`: a closed Session is recorded open again, at rest
/// ([`super::at_rest`]), its tab last among its Workspace's; its Harness resumes on its next
/// message → `Session`. An open one answers as it is.
///
/// # Errors
///
/// `unknown_session`, or what recording fails with.
pub(super) async fn reopen(shared: &Arc<Shared>, session: SessionId) -> Result<Response, Failure> {
    let (workspace, _) = super::recorded(shared, session)?;
    let _order = shared.sessions.tab_order(workspace).await;
    let (_, record) = super::recorded(shared, session)?;
    let hub = &shared.live.hub;
    let feed = hub
        .session(session)
        .ok_or(Failure::UnknownSession { session })?;
    if !record.closed {
        return Ok(Response::Session {
            summary: feed.summary(),
        });
    }
    let event = WorkspaceEvent::SessionReopened { session };
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    let state = super::at_rest_now(shared, session);
    feed.update_summary(hub, |summary| {
        summary.state = state;
        summary.closed_at = None;
    });
    let summary = super::tabs::move_in_order(shared, session, None)?;
    Ok(Response::Session { summary })
}

/// `SetSessionModel`: another model of the same Harness → `Session`.
pub(super) async fn set_model(
    shared: &Arc<Shared>,
    session: SessionId,
    model: Option<String>,
) -> Result<Response, Failure> {
    let (workspace, record) = open_record(shared, session)?;
    let told = match &model {
        Some(wanted) => {
            let choice = shared
                .sessions
                .harnesses
                .choose(Some(wanted), None, &shared.state.user_config())
                .map_err(|failure| match failure {
                    Failure::HarnessUnavailable { harness } if harness != record.harness => {
                        Failure::ModelOnOtherHarness {
                            model: wanted.clone(),
                            harness,
                        }
                    }
                    failure => failure,
                })?;
            if choice.harness != record.harness {
                return Err(Failure::ModelOnOtherHarness {
                    model: wanted.clone(),
                    harness: choice.harness,
                });
            }
            choice.harness_model
        }
        None => None,
    };
    if let Some(commands) = shared.sessions.commands(session) {
        super::command(session, &commands, |done| Command::Model {
            model: told,
            done,
        })
        .await?;
    }
    let event = WorkspaceEvent::SessionModelChanged {
        session,
        model: model.clone(),
    };
    changed(shared, workspace, session, &event, |summary| {
        summary.model = model;
    })
}

/// The longest a promotion waits for a running Harness to let go before
/// it answers.
const RETIRE_WAIT: Duration = Duration::from_secs(5);

/// How often a promotion looks whether the Harness has let go.
const RETIRE_POLL: Duration = Duration::from_millis(50);

/// `PromoteSession`: a sub-agent becomes an Orchestrator → `Session`.
/// Recorded first, so whatever starts its Harness from here on gives it a
/// root's token and playbook; a running Harness stops its turn, holds the
/// queue and lets go, so the next message starts it again as a root. Only
/// then does its summary say so, and its tab get a composer. The Session
/// that spawned it no longer owns it. An Orchestrator answers as it is.
pub(super) async fn promote(shared: &Arc<Shared>, session: SessionId) -> Result<Response, Failure> {
    let (workspace, record) = open_record(shared, session)?;
    let feed = shared
        .live
        .hub
        .session(session)
        .ok_or(Failure::UnknownSession { session })?;
    if record.lineage.depth == 0 {
        return Ok(Response::Session {
            summary: feed.summary(),
        });
    }
    let event = WorkspaceEvent::SessionPromoted { session };
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    retire(shared, session).await;
    feed.update_summary(&shared.live.hub, |summary| {
        summary.depth = 0;
        summary.parent = None;
    });
    Ok(Response::Session {
        summary: feed.summary(),
    })
}

/// Lets `session`'s Harness go, if it runs: its turn stopped first.
async fn retire(shared: &Shared, session: SessionId) {
    let Some(commands) = shared.sessions.commands(session) else {
        return;
    };
    if let Err(failure) = super::command(session, &commands, |done| Command::Retire { done }).await
    {
        // A Harness that can't be told is ending already.
        tracing::warn!(%session, ?failure, "couldn't stop a promoted Session's turn");
        return;
    }
    // shortcut: polls for the actor's end, bounded; a Harness that never ends its stopped turn keeps a sub-agent's token until it does.
    let deadline = tokio::time::Instant::now() + RETIRE_WAIT;
    while shared.sessions.commands(session).is_some() && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(RETIRE_POLL).await;
    }
}

/// `SetSessionThinking` → `Session`. A running Harness is told a level;
/// `None` takes the model's default from its next start.
pub(super) async fn set_thinking(
    shared: &Arc<Shared>,
    session: SessionId,
    thinking: Option<ThinkingLevel>,
) -> Result<Response, Failure> {
    let (workspace, _) = open_record(shared, session)?;
    if let (Some(level), Some(commands)) = (thinking, shared.sessions.commands(session)) {
        super::command(session, &commands, |done| Command::Thinking { level, done }).await?;
    }
    let event = WorkspaceEvent::SessionThinkingChanged { session, thinking };
    changed(shared, workspace, session, &event, |summary| {
        summary.thinking = thinking;
    })
}

/// `RenameSession` → `Session`.
pub(super) fn rename(
    shared: &Arc<Shared>,
    session: SessionId,
    name: &str,
) -> Result<Response, Failure> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Failure::InvalidRequest {
            field: "name".to_owned(),
        });
    }
    let (workspace, _) = open_record(shared, session)?;
    let name = name.to_owned();
    let event = WorkspaceEvent::SessionRenamed {
        session,
        name: name.clone(),
    };
    changed(shared, workspace, session, &event, |summary| {
        summary.name = Some(name);
    })
}

/// `MarkRead`: the read marker moves to the latest entry → `Done`.
pub(super) async fn mark_read(
    shared: &Arc<Shared>,
    session: SessionId,
) -> Result<Response, Failure> {
    if !told(shared, session, |done| Command::MarkRead { done }).await? {
        let (workspace, _) = super::recorded(shared, session)?;
        read_through(
            shared,
            workspace,
            session,
            shared.sessions.position(session).seq,
        )?;
    }
    Ok(Response::Done)
}

/// Tells `session`'s actor the command `make` makes, if it runs; whether
/// it did.
async fn told(
    shared: &Shared,
    session: SessionId,
    make: impl FnOnce(oneshot::Sender<Result<(), Failure>>) -> Command,
) -> Result<bool, Failure> {
    match shared.sessions.commands(session) {
        Some(commands) => super::command(session, &commands, make)
            .await
            .map(|()| true),
        None => Ok(false),
    }
}

/// Records that the user read `session` through entry `through`, unless
/// the marker is there already, and clears its unread count.
pub(super) fn read_through(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
    through: u64,
) -> Result<(), Failure> {
    let marked = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .and_then(|entry| entry.workspace.sessions.get(&session))
        .map(|record| record.read_through);
    if marked.is_some_and(|marked| marked.0 < through) {
        let event = WorkspaceEvent::SessionRead {
            session,
            through: TimelineSeq(through),
        };
        workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    }
    if let Some(feed) = shared.live.hub.session(session) {
        feed.update_summary(&shared.live.hub, |summary| summary.unread = 0);
    }
    Ok(())
}

/// `session`'s record, unless it was closed.
fn open_record(
    shared: &Shared,
    session: SessionId,
) -> Result<(WorkspaceId, ensemblr_core::SessionRecord), Failure> {
    let (workspace, record) = super::recorded(shared, session)?;
    if record.closed {
        return Err(Failure::SessionClosed { session });
    }
    Ok((workspace, record))
}

/// Records `event` about `session`, puts `change` into its summary, and
/// answers the summary.
fn changed(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
    event: &WorkspaceEvent,
    change: impl FnOnce(&mut ensemblr_protocol::SessionSummary),
) -> Result<Response, Failure> {
    workspaces::record(shared, workspace, event, |_| Ok(()))?;
    let feed = shared
        .live
        .hub
        .session(session)
        .ok_or(Failure::UnknownSession { session })?;
    feed.update_summary(&shared.live.hub, change);
    Ok(Response::Session {
        summary: feed.summary(),
    })
}
