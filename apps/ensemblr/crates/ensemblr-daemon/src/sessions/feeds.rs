//! A Session's feed in the hub: who is subscribed to it, how one is made for
//! a Session at rest, and how it follows the Session's record.

use std::sync::Arc;

use ensemblr_core::{SessionId, SessionRecord, WorkspaceId};
use ensemblr_protocol::{Failure, RequestId, Response, SessionState};

use super::{Position, followup, mode_of, recorded, timeline_end};
use crate::hub::sessions::{SessionFeed, deliver};
use crate::metrics::add;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;
use crate::state::lock;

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
pub(crate) fn opened(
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
pub(super) fn register(shared: &Shared, id: SessionId, record: &SessionRecord) {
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
