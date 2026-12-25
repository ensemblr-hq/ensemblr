//! A Session says once that its Connectors are down: what it has said, and
//! which of its notices its timeline keeps.

use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, SessionNotice};

use super::{actor, normalize};
use crate::hub::sessions::SessionFeed;
use crate::shared::Shared;
use crate::state::lock;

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
