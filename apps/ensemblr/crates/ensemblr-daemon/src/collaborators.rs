//! Builder C (phase 16): Collaborators on a Workspace (Concierge ADR 0086,
//! 0098). The owner invites an Account that exists on the same server by
//! email, sealing every key epoch to it, and removes one with a new epoch.
//! A Collaborator's Machines run their own turns with their own Harness
//! logins, start in Approval required and share the Workspace lease.
//!
//! This module writes the events: `ProjectShared` once, so a Collaborator
//! can map or clone the Project by its remote, then `CollaboratorInvited`
//! or `CollaboratorRemoved`. A's envelope reads them for the server's
//! `invites`, `removes` and `sealed`, sealing to the public key pinned
//! here (`pinned_keys`) at the invitation; a fingerprint that differs
//! from the pinned one shows as changed.

mod directory;

use std::collections::HashMap;
use std::sync::Arc;

use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::sync::{SyncEvent, WorkspaceSync, fold};
use ensemblr_core::{AccountId, EmailAddress, Workspace, WorkspaceId};
use ensemblr_event::Recorded;
use ensemblr_protocol::{Failure, Response, SyncFailure, SyncResponse};
use rusqlite::params;

pub(crate) use self::directory::{Directory, FoundAccount};
use crate::lease::Folded;
use crate::shared::Shared;
use crate::sync::port::SyncProblem;

/// `Sync(Workspace)` once the Account at `email` is invited.
pub(crate) async fn invite(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    email: EmailAddress,
) -> Result<Response, Failure> {
    let directory = directory::of(shared);
    let folded = owned(shared, directory, workspace)?;
    let found = directory
        .find_account(&email)
        .await
        .map_err(|found| problem(&found))?
        .ok_or_else(|| {
            Failure::Sync(SyncFailure::AccountNotFound {
                email: email.clone(),
            })
        })?;
    let invited = folded
        .sync
        .collaborators
        .get(&found.account)
        .is_some_and(|collaborator| !collaborator.removed);
    if !invited {
        if folded.sync.project.is_none() {
            share_project(shared, workspace)?;
        }
        pin(shared, &found).map_err(|error| crate::workspaces::internal(&error))?;
        record(
            shared,
            workspace,
            SyncEvent::CollaboratorInvited {
                account: found.account,
                email,
                fingerprint: found.fingerprint,
            },
        )?;
    }
    Ok(answer(shared, workspace))
}

/// `Sync(Workspace)` once `account` is removed.
#[expect(
    clippy::unused_async,
    reason = "`sync::handle` awaits each part's answer"
)]
pub(crate) async fn remove(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    account: AccountId,
) -> Result<Response, Failure> {
    let folded = owned(shared, directory::of(shared), workspace)?;
    let Some(collaborator) = folded.sync.collaborators.get(&account) else {
        return Err(Failure::Sync(SyncFailure::Unknown {
            id: account.to_string(),
        }));
    };
    if !collaborator.removed {
        record(
            shared,
            workspace,
            SyncEvent::CollaboratorRemoved { account },
        )?;
    }
    Ok(answer(shared, workspace))
}

/// `workspace`, folded from `events`, as this Machine runs it (Concierge
/// ADR 0086): in a Workspace another Account shares with this one, turns
/// start in Approval required, and only this Machine's own Permission mode
/// changes move it, never its owner's.
pub(crate) fn seen_here(
    shared: &Shared,
    workspace: Option<Workspace>,
    events: &[Recorded<String>],
) -> Option<Workspace> {
    let mut workspace = workspace?;
    let Some(account) = shared.sync.engine.account() else {
        return Some(workspace);
    };
    let here = shared.state.store().machine();
    let mut sync = WorkspaceSync::default();
    let mut mode = Some(PermissionMode::ApprovalRequired);
    for event in events {
        match ensemblr_event::from_json::<WorkspaceEvent>(&event.payload) {
            Ok(WorkspaceEvent::Sync(read)) => {
                sync = fold(sync, event.id, &read);
            }
            Ok(WorkspaceEvent::PermissionModeChanged { mode: changed })
                if event.id.machine == here =>
            {
                mode = changed;
            }
            _ => {}
        }
    }
    let invited = sync.collaborators.get(&account);
    if invited.is_some_and(|collaborator| !collaborator.removed) {
        workspace.permission_mode = mode;
    }
    Some(workspace)
}

/// Each Collaborator's fingerprint as this Machine first pinned it.
pub(crate) fn pinned(shared: &Shared) -> HashMap<AccountId, String> {
    let read = shared.state.store().read(|connection| {
        let mut statement =
            connection.prepare_cached("SELECT account, fingerprint FROM pinned_keys")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut pinned = HashMap::new();
        for row in rows {
            let (account, fingerprint) = row?;
            if let Ok(account) = account.parse() {
                pinned.insert(account, fingerprint);
            }
        }
        Ok(pinned)
    });
    read.unwrap_or_else(|error| {
        tracing::error!(%error, "couldn't read the pinned keys");
        HashMap::new()
    })
}

/// `workspace`'s sync, when this Machine is signed in and its Account owns
/// it: its events began on one of the Account's Machines.
fn owned(
    shared: &Shared,
    directory: &impl Directory,
    workspace: WorkspaceId,
) -> Result<Folded, Failure> {
    if !directory.signed_in() {
        return Err(Failure::Sync(SyncFailure::NotSignedIn));
    }
    if !shared.state.records().workspaces.contains_key(&workspace) {
        return Err(Failure::Sync(SyncFailure::Unknown {
            id: workspace.to_string(),
        }));
    }
    let folded = shared.sync.leases.folded(shared, workspace);
    let stream = shared.sync.leases.stream(shared);
    let owner = folded
        .created_by
        .is_some_and(|machine| Some(machine) == stream || directory.owns(machine));
    if owner {
        Ok(folded)
    } else {
        Err(Failure::Sync(SyncFailure::NotTheOwner))
    }
}

/// Records what a Collaborator needs of `workspace`'s Project.
fn share_project(shared: &Shared, workspace: WorkspaceId) -> Result<(), Failure> {
    let (project, name, remote) = {
        let records = shared.state.records();
        let project = records
            .workspaces
            .get(&workspace)
            .map(|entry| entry.workspace.project)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        let entry = records
            .projects
            .get(&project)
            .ok_or(Failure::UnknownProject { project })?;
        (
            project,
            entry.project.name.clone(),
            entry.project.remote.clone(),
        )
    };
    let Some(remote) = remote else {
        return Err(Failure::Sync(SyncFailure::ProjectNotHere {
            project,
            remote: None,
        }));
    };
    record(shared, workspace, SyncEvent::ProjectShared { name, remote })
}

/// Pins `found`'s key unless one is pinned already.
fn pin(shared: &Shared, found: &FoundAccount) -> Result<(), crate::store::StoreError> {
    shared.state.store().local(|sql| {
        sql.execute(
            "INSERT INTO pinned_keys (account, public_key, fingerprint) VALUES (?1, ?2, ?3)
             ON CONFLICT (account) DO NOTHING",
            params![
                found.account.to_string(),
                found.public_key,
                found.fingerprint
            ],
        )?;
        Ok(())
    })
}

/// Records `event` on `workspace`'s Subject, and tells the feed.
fn record(shared: &Shared, workspace: WorkspaceId, event: SyncEvent) -> Result<(), Failure> {
    let event = WorkspaceEvent::Sync(event);
    shared
        .state
        .store()
        .record(
            ensemblr_core::events::WORKSPACE,
            workspace.uuid(),
            &event,
            |_| Ok(()),
        )
        .map_err(|error| crate::workspaces::internal(&error))?;
    crate::sync::feed::workspaces_changed(shared);
    Ok(())
}

/// `Sync(Workspace)` with `workspace`'s view.
fn answer(shared: &Shared, workspace: WorkspaceId) -> Response {
    Response::Sync(SyncResponse::Workspace {
        workspace: crate::lease::view_of(shared, workspace),
    })
}

/// The failure a server `problem` answers.
fn problem(problem: &SyncProblem) -> Failure {
    Failure::Sync(match problem {
        SyncProblem::NotSignedIn => SyncFailure::NotSignedIn,
        SyncProblem::ServerTooOld => SyncFailure::ServerTooOld,
        SyncProblem::AccountFull => SyncFailure::AccountFull,
        SyncProblem::TooLarge { size, limit } => SyncFailure::BundleTooLarge {
            size: *size,
            limit: *limit,
        },
        SyncProblem::Offline
        | SyncProblem::Timeout
        | SyncProblem::Refused(_)
        | SyncProblem::Io(_) => SyncFailure::ServerUnreachable,
    })
}
