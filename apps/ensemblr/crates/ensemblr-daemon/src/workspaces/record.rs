//! The one writer of the Workspaces' records (ADR 0265). Every change is made
//! and told under [`crate::state::State::recording`], so memory and feeds end
//! as the log ends, and what to tell is read off the difference between the
//! record before and after. These functions take that lock: never call one
//! with its guard, the store's or the records' held, nor from a `local`
//! closure.

#[cfg(test)]
mod tests;

use ensemblr_core::events::{self, WorkspaceEvent, fold_workspace};
use ensemblr_core::{Lifecycle, SessionId, SessionRecord, Source, Workspace, WorkspaceId};
use ensemblr_protocol::Failure;
use rusqlite::Transaction;

use super::{detail_of, internal, live_child, live_worktree};
use crate::integrations::trackers;
use crate::sessions;
use crate::shared::Shared;
use crate::state::WorkspaceEntry;
use crate::store::StoreError;

/// [`record_events`] for one `event`.
///
/// # Errors
///
/// As [`record_events`].
pub(crate) fn record(
    shared: &Shared,
    workspace: WorkspaceId,
    event: &WorkspaceEvent,
    local: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
) -> Result<(), Failure> {
    record_events(shared, workspace, std::slice::from_ref(event), local)
}

/// Appends `events` about `workspace`, with `local` in the same transaction,
/// folds them into the record and tells everyone who shows what changed. A
/// batch opening a Session takes the Workspace operation lock for this write
/// and checks that every opening still has a live worktree.
///
/// # Errors
///
/// A busy Workspace or a worktree that isn't live for an opening, and a
/// failed write. Nothing changes then and nobody is told.
pub(crate) fn record_events(
    shared: &Shared,
    workspace: WorkspaceId,
    events: &[WorkspaceEvent],
    local: impl FnOnce(&Transaction<'_>) -> Result<(), StoreError>,
) -> Result<(), Failure> {
    let opening = events
        .iter()
        .any(|event| matches!(event, WorkspaceEvent::SessionOpened { .. }));
    let _held = opening
        .then(|| shared.state.workspace_lock(workspace))
        .transpose()?;
    if opening {
        live_worktree(shared, workspace)?;
        for event in events {
            if let WorkspaceEvent::SessionOpened {
                worktree: Some(child),
                ..
            } = event
            {
                live_child(shared, workspace, *child)?;
            }
        }
    }
    let _recording = shared.state.recording();
    shared
        .state
        .store()
        .record_events(events::WORKSPACE, workspace.uuid(), events, local)
        .map_err(|error| internal(&error))?;
    let before = {
        let mut records = shared.state.records_mut();
        let Some(entry) = records.workspaces.get_mut(&workspace) else {
            return Ok(());
        };
        let folded = events
            .iter()
            .try_fold(entry.workspace.clone(), |record, event| {
                fold_workspace(Some(record), workspace, event)
            });
        match folded {
            Some(folded) => Some(std::mem::replace(&mut entry.workspace, folded)),
            None => records
                .workspaces
                .remove(&workspace)
                .map(|entry| entry.workspace),
        }
    };
    settle(shared, workspace, before.as_ref());
    if events.iter().any(|event| {
        matches!(
            event,
            WorkspaceEvent::Archived { .. } | WorkspaceEvent::Deleted
        )
    }) {
        crate::automation::pickup::takes::changed(shared);
        crate::fleet::runner::ended(shared);
    }
    Ok(())
}

/// Changes what this Machine keeps about `workspace` beside its record (its
/// work, setup, settings, setup mark, archive) as `change` says, and shows it.
/// `change` runs under the records' lock, so it does no I/O. Nothing happens
/// for a Workspace that isn't here.
pub(crate) fn change(
    shared: &Shared,
    workspace: WorkspaceId,
    change: impl FnOnce(&mut WorkspaceEntry),
) {
    let _recording = shared.state.recording();
    {
        let mut records = shared.state.records_mut();
        let Some(entry) = records.workspaces.get_mut(&workspace) else {
            return;
        };
        change(entry);
    }
    show(shared, workspace);
}

/// Puts `entry` in the records, whole: a Workspace made here, or one a Move
/// brought. The caller has written the store. Feeds kept from an earlier copy
/// follow the new record. A Workspace that wasn't here isn't shown: the caller
/// [`publish`]es it once it has its name.
pub(crate) fn insert(shared: &Shared, entry: WorkspaceEntry) {
    let _recording = shared.state.recording();
    let workspace = entry.workspace.id;
    let before = shared
        .state
        .records_mut()
        .workspaces
        .insert(workspace, entry);
    settle(
        shared,
        workspace,
        before.as_ref().map(|entry| &entry.workspace),
    );
}

/// Shows `workspace` as it is now. Only for what isn't in its entry: a new
/// Workspace, a child's numbers, a Project's personal Permission mode.
pub(crate) fn publish(shared: &Shared, workspace: WorkspaceId) {
    let _recording = shared.state.recording();
    show(shared, workspace);
}

/// [`publish`] for every Workspace, as the daemon starts.
pub(crate) fn publish_all(shared: &Shared) {
    let _recording = shared.state.recording();
    let workspaces: Vec<_> = shared.state.records().workspaces.keys().copied().collect();
    for workspace in workspaces {
        show(shared, workspace);
    }
}

/// Tells everyone who shows `workspace` how its record differs from `before`,
/// `None` for a Workspace that wasn't here. The caller holds `recording` and
/// no other lock.
fn settle(shared: &Shared, workspace: WorkspaceId, before: Option<&Workspace>) {
    let (sessions, issue, exists) = {
        let records = shared.state.records();
        let after = records
            .workspaces
            .get(&workspace)
            .map(|entry| &entry.workspace);
        if before == after {
            return;
        }
        let sessions: Vec<(SessionId, SessionRecord)> = after
            .into_iter()
            .flat_map(|after| &after.sessions)
            .filter(|(id, record)| before.and_then(|b| b.sessions.get(id)) != Some(*record))
            .map(|(id, record)| (*id, record.clone()))
            .collect();
        (
            sessions,
            takes_an_issue(before) != takes_an_issue(after),
            after.is_some(),
        )
    };
    for (session, record) in &sessions {
        sessions::follow(shared, *session, record);
    }
    if !exists {
        shared.live.hub.remove_workspace(workspace);
    } else if before.is_some() {
        show(shared, workspace);
    }
    if issue {
        trackers::changed(shared);
    }
}

/// [`publish`] for every live Workspace with a forge issue in its Batch, whose
/// keys follow the Backlog's cache. The hub drops what didn't change.
pub(crate) fn publish_batches(shared: &Shared) {
    let _recording = shared.state.recording();
    let workspaces: Vec<_> = shared
        .state
        .records()
        .workspaces
        .values()
        .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
        .filter(|entry| trackers::has_forge_issue(&entry.workspace.issues))
        .map(|entry| entry.workspace.id)
        .collect();
    for workspace in workspaces {
        show(shared, workspace);
    }
}

/// Puts `workspace` as it is now to the hub, and its Permission mode to its
/// Sessions' feeds. The caller holds `recording`.
fn show(shared: &Shared, workspace: WorkspaceId) {
    let forge = trackers::ForgeKeys::read(shared, |one| one.id == workspace);
    let (detail, sessions) = {
        let records = shared.state.records();
        let Some(entry) = records.workspaces.get(&workspace) else {
            return;
        };
        let sessions: Vec<_> = entry.workspace.sessions.keys().copied().collect();
        (detail_of(shared, &records, entry, &forge), sessions)
    };
    for session in sessions {
        if let Some(feed) = shared.live.hub.session(session) {
            feed.set_mode(detail.summary.permission_mode);
        }
    }
    shared.live.hub.put_workspace(detail);
}

/// Whether the Backlog leaves an issue out for `workspace`: a live one made
/// from it.
fn takes_an_issue(workspace: Option<&Workspace>) -> bool {
    workspace.is_some_and(|workspace| {
        workspace.lifecycle == Lifecycle::Live && matches!(workspace.source, Source::Issue { .. })
    })
}
