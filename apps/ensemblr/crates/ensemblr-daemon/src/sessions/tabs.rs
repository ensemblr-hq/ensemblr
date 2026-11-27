//! The chat tabs' order (phase 8, Builder A): the daemon's, as the
//! Board's is (ADR 0105), so the app's strip and phase 12's `list_tabs`
//! agree. A Session's tab sorts by `(rank, id)` among its Workspace's
//! Sessions that aren't closed; `MoveSession` gives it a rank between its
//! new neighbours' (`ensemblr_core::board::rank_between`), records
//! `WorkspaceEvent::SessionMoved`, and updates its feed's summary, which
//! reaches every summaries subscriber.
//!
//! New Sessions start with the empty rank until a Workspace has an open
//! ranked tab. Then they take a rank above every open tab. Moving a tab
//! among equal ranks (including empty ones) gives the intervening tabs
//! ranks in the order they had, as on the Board (`workspaces::board`).

use std::sync::Arc;

use ensemblr_core::board::rank_between;
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::{SessionId, SessionRecord, WorkspaceId};
use ensemblr_protocol::{Failure, SessionSummary};
use rusqlite::Transaction;

use super::recorded;
use crate::shared::Shared;
use crate::store::StoreError;
use crate::workspaces;

/// Opens `session` in `workspace` with `record`, appending a rank after the
/// highest open rank if one exists. The opening, rank and `local` commit
/// together. Returns the rank the new feed must publish. The caller holds
/// the Session's start lock and the tab-order lock until that feed is visible.
pub(super) fn record_opened(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
    record: &SessionRecord,
    local: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
) -> Result<String, Failure> {
    if super::open::taken(shared, session) {
        return Err(Failure::InvalidRequest {
            field: "id".to_owned(),
        });
    }
    let rank = append_rank(shared, workspace);
    let mut events = vec![WorkspaceEvent::SessionOpened {
        session,
        harness: record.harness,
        model: record.model.clone(),
        thinking: record.thinking,
        harness_session: record.harness_session,
        branch_of: record.branch_of,
        modes: record.modes,
        lineage: record.lineage,
        worktree: record.worktree,
    }];
    if let Some(rank) = &rank {
        events.push(WorkspaceEvent::SessionMoved {
            session,
            rank: rank.clone(),
        });
    }
    workspaces::record_events(shared, workspace, &events, local)?;
    Ok(rank.unwrap_or_default())
}

/// Returns the rank after the highest non-empty rank among `workspace`'s
/// open Sessions, or none before its first reorder.
fn append_rank(shared: &Shared, workspace: WorkspaceId) -> Option<String> {
    let records = shared.state.records();
    let entry = records.workspaces.get(&workspace)?;
    let highest = entry
        .workspace
        .sessions
        .values()
        .filter(|record| !record.closed && !record.rank.is_empty())
        .map(|record| record.rank.as_str())
        .max()?;
    Some(rank_between(Some(highest), None))
}

/// `MoveSession`: puts `session`'s tab before `before`'s, or last → its
/// summary.
///
/// # Errors
///
/// `unknown_session` for either; `session_closed`; `invalid_request`
/// (field `before`) for a Session of another Workspace, or itself.
pub(crate) async fn move_session(
    shared: &Arc<Shared>,
    session: SessionId,
    before: Option<SessionId>,
) -> Result<SessionSummary, Failure> {
    let (workspace, _) = recorded(shared, session)?;
    let _order = shared.sessions.tab_order(workspace).await;
    move_in_order(shared, session, before)
}

/// Moves `session` before `before` in its Workspace, or last when absent.
/// The caller holds that Workspace's tab-order lock through the update.
pub(super) fn move_in_order(
    shared: &Shared,
    session: SessionId,
    before: Option<SessionId>,
) -> Result<SessionSummary, Failure> {
    let (workspace, record) = recorded(shared, session)?;
    if record.closed {
        return Err(Failure::SessionClosed { session });
    }
    let refused = || Failure::InvalidRequest {
        field: "before".to_owned(),
    };
    if let Some(before) = before {
        let (theirs, _) = recorded(shared, before)?;
        if theirs != workspace || before == session {
            return Err(refused());
        }
    }
    let (others, current) = tabs(shared, workspace, session);
    let at = match before {
        None => others.len(),
        Some(before) => others
            .iter()
            .position(|(id, _)| *id == before)
            .ok_or_else(refused)?,
    };
    let planned = plan(&others, (current.as_str(), session), at);
    for (tab, rank) in planned.renumber {
        moved(shared, workspace, tab, rank)?;
    }
    if let Some(rank) = planned.rank {
        moved(shared, workspace, session, rank)?;
    }
    shared
        .live
        .hub
        .session(session)
        .map(|feed| feed.summary())
        .ok_or(Failure::UnknownSession { session })
}

/// `workspace`'s open tabs but `session`'s, sorted by `(rank, id)`, and
/// `session`'s rank.
fn tabs(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
) -> (Vec<(SessionId, String)>, String) {
    let records = shared.state.records();
    let Some(entry) = records.workspaces.get(&workspace) else {
        return (Vec::new(), String::new());
    };
    let sessions = &entry.workspace.sessions;
    let mut others: Vec<(SessionId, String)> = sessions
        .iter()
        .filter(|(id, record)| **id != session && !record.closed)
        .map(|(id, record)| (*id, record.rank.clone()))
        .collect();
    others.sort_by(|one, two| (&one.1, one.0).cmp(&(&two.1, two.0)));
    let current = sessions
        .get(&session)
        .map(|record| record.rank.clone())
        .unwrap_or_default();
    (others, current)
}

/// Records `tab`'s new `rank` and tells its feed's subscribers.
fn moved(
    shared: &Shared,
    workspace: WorkspaceId,
    tab: SessionId,
    rank: String,
) -> Result<(), Failure> {
    let event = WorkspaceEvent::SessionMoved {
        session: tab,
        rank: rank.clone(),
    };
    workspaces::record(shared, workspace, &event, |_| Ok(()))?;
    if let Some(feed) = shared.live.hub.session(tab) {
        feed.update_summary(&shared.live.hub, |summary| summary.rank = rank);
    }
    Ok(())
}

/// What one move records.
#[derive(Debug, Default, PartialEq, Eq)]
struct Move {
    /// The tab's new rank; `None` when it is where it was asked to go.
    rank: Option<String>,
    /// The tabs after it that take a rank first, with it.
    renumber: Vec<(SessionId, String)>,
}

/// The move into `tabs`, the open tabs but the moving one sorted by
/// `(rank, id)`, at `at` (before `tabs[at]`, or last); `current` is the
/// moving tab's rank and id.
fn plan(tabs: &[(SessionId, String)], current: (&str, SessionId), at: usize) -> Move {
    let (rank, id) = current;
    let now = tabs.partition_point(|(tab, tab_rank)| (tab_rank.as_str(), *tab) < (rank, id));
    if now == at {
        return Move::default();
    }
    let below = at
        .checked_sub(1)
        .and_then(|index| tabs.get(index))
        .map(|(_, rank)| rank.as_str());
    // The first tab from `at` on whose rank a key can go under.
    let above = tabs
        .iter()
        .skip(at)
        .position(|(_, rank)| rank.as_str() > below.unwrap_or_default())
        .map_or(tabs.len(), |offset| at + offset);
    let ceiling = tabs.get(above).map(|(_, rank)| rank.as_str());
    let rank = rank_between(below, ceiling);
    let mut last = rank.clone();
    let renumber = tabs
        .get(at..above)
        .unwrap_or_default()
        .iter()
        .map(|(tab, _)| {
            last = rank_between(Some(&last), ceiling);
            (*tab, last.clone())
        })
        .collect();
    Move {
        rank: Some(rank),
        renumber,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;

    use super::{Move, plan};

    fn ids(count: u128) -> Vec<SessionId> {
        (1..=count)
            .map(|n| SessionId::from_uuid(uuid::Uuid::from_u128(n)))
            .collect()
    }

    /// `tabs` with `moved` put in, sorted by `(rank, id)`.
    fn order(tabs: &[(SessionId, String)], moved: SessionId, plan: &Move) -> Vec<SessionId> {
        let mut all: Vec<(SessionId, String)> = tabs
            .iter()
            .map(|(tab, rank)| {
                let renumbered = plan.renumber.iter().find(|(one, _)| one == tab);
                (
                    *tab,
                    renumbered.map_or_else(|| rank.clone(), |(_, rank)| rank.clone()),
                )
            })
            .collect();
        all.push((moved, plan.rank.clone().unwrap_or_default()));
        all.sort_by(|one, two| (&one.1, one.0).cmp(&(&two.1, two.0)));
        all.into_iter().map(|(tab, _)| tab).collect()
    }

    #[test]
    fn a_tab_moved_before_never_moved_ones_ranks_them_first() {
        let ids = ids(4);
        let tabs: Vec<(SessionId, String)> =
            ids[..3].iter().map(|id| (*id, String::new())).collect();
        let moving = ids[3];
        let planned = plan(&tabs, ("", moving), 1);
        assert_eq!(planned.renumber.len(), 2, "{planned:?}");
        assert_eq!(
            order(&tabs, moving, &planned),
            [ids[0], ids[3], ids[1], ids[2]]
        );
    }

    #[test]
    fn a_tab_moved_last_takes_a_rank_above_every_other() {
        let ids = ids(3);
        let tabs = vec![(ids[1], "m".to_owned()), (ids[2], "t".to_owned())];
        let planned = plan(&tabs, ("", ids[0]), 2);
        assert_eq!(planned.renumber.len(), 0);
        assert_eq!(order(&tabs, ids[0], &planned), [ids[1], ids[2], ids[0]]);
    }

    #[test]
    fn a_tab_already_there_doesnt_move() {
        let ids = ids(3);
        let tabs = vec![(ids[0], "a".to_owned()), (ids[2], "c".to_owned())];
        assert_eq!(plan(&tabs, ("b", ids[1]), 1), Move::default());
    }
}
