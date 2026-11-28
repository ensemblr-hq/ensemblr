//! What a request decided about a Session (a mode change, a plan's
//! decision), recorded in its timeline. A running Session's actor writes
//! its timeline, so the entries go to it (`Command::Record`), and it
//! publishes the state they leave; a Session whose Harness doesn't run
//! gets them written here, after its last entry, while no start can begin.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::plan::PlanState;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_protocol::SessionState;

use super::super::actor::{Actor, Command};
use crate::shared::Shared;
use crate::state::lock;
use crate::store::TimelineRow;

/// Records `entries` in `session`'s timeline, in order.
pub(crate) async fn note(shared: &Arc<Shared>, session: SessionId, entries: Vec<EntryKind>) {
    if entries.is_empty() {
        return;
    }
    if told(shared, session, &entries).await {
        return;
    }
    // No start begins while this is held, so nothing else writes here.
    let _one = shared.sessions.reopening(session).await;
    note_locked(shared, session, entries).await;
}

/// Records `entries` while the caller holds `session`'s start lock.
pub(crate) async fn note_locked(shared: &Shared, session: SessionId, entries: Vec<EntryKind>) {
    if !told(shared, session, &entries).await {
        idle(shared, session, entries).await;
    }
}

/// Gives `session`'s actor `entries`, if one runs. Whether it took them.
async fn told(shared: &Shared, session: SessionId, entries: &[EntryKind]) -> bool {
    let Some(commands) = shared.sessions.commands(session) else {
        return false;
    };
    let entries = entries.to_vec();
    super::super::command(session, &commands, |done| Command::Record { entries, done })
        .await
        .is_ok()
}

/// Writes `entries` after `session`'s last entry, for a Session whose
/// Harness doesn't run, and shows the state its plan leaves it in.
async fn idle(shared: &Shared, session: SessionId, entries: Vec<EntryKind>) {
    let hub = &shared.live.hub;
    let Some(feed) = hub.session(session) else {
        return;
    };
    let mut position = shared.sessions.position(session);
    for kind in entries {
        position.seq += 1;
        let entry = TimelineEntry {
            seq: TimelineSeq(position.seq),
            turn: position.turn,
            at: chrono::Utc::now().timestamp_millis(),
            parent_call: None,
            kind,
        };
        match TimelineRow::new(session, &entry) {
            Ok(row) => {
                let bytes = row.bytes();
                shared.sessions.writer.push(row).await;
                feed.entry(hub, entry, None, bytes);
                feed.update_summary(hub, |summary| {
                    summary.unread = summary.unread.saturating_add(1);
                });
            }
            Err(error) => {
                tracing::error!(%session, %error, "couldn't encode a timeline entry");
            }
        }
    }
    lock(&shared.sessions.positions).insert(session, position);
    let pending = super::super::recorded(shared, session)
        .ok()
        .and_then(|(_, record)| record.plan)
        .is_some_and(|plan| plan.state == PlanState::Pending);
    let state = feed.summary().state;
    if matches!(state, SessionState::Idle | SessionState::AwaitingPlanReview) {
        let state = if pending {
            SessionState::AwaitingPlanReview
        } else {
            SessionState::Idle
        };
        feed.set_state(hub, state);
    }
}

impl Actor {
    /// `Command::Record`: `entries` in the timeline, then the state the
    /// Session is in now (a plan that stopped waiting no longer holds it).
    pub(in crate::sessions) async fn record_entries(&mut self, entries: Vec<EntryKind>) {
        for kind in entries {
            self.out.record(kind, None).await;
        }
        self.publish_gate();
    }
}
