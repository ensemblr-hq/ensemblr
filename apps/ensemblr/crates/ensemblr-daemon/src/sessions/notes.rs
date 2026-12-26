//! What phase 11's files part (checkpoints, linked directories) asks of a
//! Session from outside it: stop its Harness without closing it, so the
//! next message starts it again, resumed, with new linked directories;
//! record a notice in its timeline, such as a restore's; and have every
//! entry so far in the store, so a checkpoint finds its prompt.

use std::sync::Arc;

use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use tokio::sync::oneshot;

use super::actor::Command;
use crate::shared::Shared;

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
/// store now. Returns whether the store couldn't take some yet.
pub(crate) fn flush_timeline(shared: &Shared) -> bool {
    shared.sessions.writer.flush(shared)
}

/// Records `notice` at the end of `session`'s timeline, the way a mode
/// change is (`modes::note`): through its actor while it runs, else after
/// its last entry, where its next start picks up.
pub(crate) async fn note(shared: &Arc<Shared>, session: SessionId, notice: SessionNotice) {
    super::modes::note(
        shared,
        session,
        vec![EntryKind::Notice {
            notice,
            detail: None,
        }],
    )
    .await;
}
