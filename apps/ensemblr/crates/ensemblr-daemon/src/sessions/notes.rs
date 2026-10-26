//! What phase 11's files part (checkpoints, linked directories) asks of a
//! Session from outside it: stop its Harness without closing it, so the
//! next message starts it again, resumed, with new linked directories;
//! record a notice in its timeline, such as a restore's; and have every
//! entry so far in the store, so a checkpoint finds its prompt.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineEntry, TimelineSeq};
use tokio::sync::oneshot;

use super::actor::Command;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::TimelineRow;

/// Stops `session`'s Harness if it runs, without closing the Session: its
/// next message starts it again, resumed. Whether one ran.
pub(crate) async fn stop(shared: &Shared, session: SessionId) -> bool {
    let Some(commands) = shared.sessions.commands(session) else {
        return false;
    };
    let (done, stopped) = oneshot::channel();
    if commands.send(Command::Close { done }).await.is_err() {
        return false;
    }
    let _ended = stopped.await;
    true
}

/// Writes every timeline entry waiting for the writer's tick into the
/// store now.
pub(crate) fn flush_timeline(shared: &Shared) {
    shared.sessions.writer.flush(shared);
}

/// Records `notice` at the end of `session`'s timeline: through its actor
/// while it runs, else after its last entry, where its next start picks
/// up.
pub(crate) async fn note(shared: &Arc<Shared>, session: SessionId, notice: SessionNotice) {
    let mut kind = EntryKind::Notice { notice };
    if let Some(commands) = shared.sessions.commands(session) {
        let (done, noted) = oneshot::channel();
        match commands.send(Command::Note { kind, done }).await {
            Ok(()) => {
                let _noted = noted.await;
                return;
            }
            // The actor ended meanwhile, and kept where its timeline ends.
            Err(unsent) => match unsent.0 {
                Command::Note { kind: back, .. } => kind = back,
                _ => return,
            },
        }
    }
    append(shared, session, kind).await;
}

/// Adds `kind` after the last entry of `session`, whose Harness doesn't
/// run, as the actor would: stored, published, counted unread.
async fn append(shared: &Shared, session: SessionId, kind: EntryKind) {
    let Some(feed) = shared.live.hub.session(session) else {
        return;
    };
    let (seq, turn) = {
        let mut positions = lock(&shared.sessions.positions);
        let position = positions.entry(session).or_default();
        position.seq += 1;
        (position.seq, position.turn)
    };
    let entry = TimelineEntry {
        seq: TimelineSeq(seq),
        turn,
        at: chrono::Utc::now().timestamp_millis(),
        parent_call: None,
        kind,
    };
    let bytes = match TimelineRow::new(session, &entry) {
        Ok(row) => {
            let bytes = row.bytes();
            shared.sessions.writer.push(row).await;
            bytes
        }
        Err(error) => {
            tracing::error!(%session, %error, "couldn't encode a notice");
            return;
        }
    };
    let hub = &shared.live.hub;
    feed.entry(hub, entry, None, bytes);
    feed.update_summary(hub, |summary| {
        summary.unread = summary.unread.saturating_add(1);
    });
}
