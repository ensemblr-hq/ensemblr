//! What `decide` reads about a call besides the table: the caller's [`Moment`] (its Session's Plan Mode and AFK from
//! phase 11's snapshot, its Workspace's Permission mode as it is now); and
//! the [`OpFacts`] its arguments and the records say.

use ensemblr_control::args::conversation::{self, NEW_WORKTREE};
use ensemblr_control::audience::OpFacts;
use ensemblr_control::frontier::is_frontier;
use ensemblr_control::{Moment, OpArgs, Origin, OriginKind};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{SessionId, WorkspaceId};

use crate::shared::Shared;
use crate::state::lock;

/// `origin`'s moment, acting in `workspace`: `None` when its Session or
/// Workspace isn't recorded, so the call fails closed. An automation run has
/// nobody to confirm anything, so AFK is on for it: a control write is
/// approved at the dispatch boundary, and a peer or a frontier model is
/// refused (ADR 0251).
pub(super) fn moment(
    shared: &Shared,
    origin: &Origin,
    workspace: Option<WorkspaceId>,
) -> Option<Moment> {
    let live = origin
        .session()
        .and_then(|session| shared.agent.modes.facts(session))
        .map(|facts| facts.modes);
    let records = shared.state.records();
    let mode = |workspace: WorkspaceId| {
        records
            .workspaces
            .get(&workspace)
            .map(|entry| crate::sessions::mode_of(shared, &records, entry))
    };
    let (modes, mode) = match origin.kind {
        OriginKind::Session { session, .. } => {
            let entry = records.workspaces.get(&origin.workspace?)?;
            let recorded = entry.workspace.sessions.get(&session)?.modes;
            (live.unwrap_or(recorded), mode(entry.workspace.id)?)
        }
        OriginKind::Terminal { .. } => (SessionModes::OFF, mode(origin.workspace?)?),
        // The Concierge has no modes of its own (it states them per spawn);
        // it acts in the Workspace it names. A write with no Workspace yet,
        // such as create_workspace, uses the app default. The Bridge acts in
        // none and calls no writes.
        OriginKind::Concierge { .. } | OriginKind::Bridge | OriginKind::Automation { .. } => (
            if matches!(origin.kind, OriginKind::Automation { .. }) {
                SessionModes {
                    plan: false,
                    afk: true,
                }
            } else {
                SessionModes::OFF
            },
            workspace.and_then(mode).unwrap_or_else(|| {
                shared
                    .state
                    .user_config()
                    .permission_mode
                    .unwrap_or_default()
            }),
        ),
    };
    Some(Moment {
        plan: modes.plan,
        afk: modes.afk,
        mode,
    })
}

/// What `args` say that the denials and overlays read, in `workspace`.
pub(super) fn facts(
    shared: &Shared,
    origin: &Origin,
    workspace: Option<WorkspaceId>,
    args: &OpArgs,
) -> OpFacts {
    match args {
        OpArgs::Conversation(conversation::Args::StartConversation(start)) => OpFacts {
            peer: start.peer == Some(true),
            frontier_model: start
                .model
                .as_deref()
                .is_some_and(|model| frontier_unapproved(shared, origin, workspace, model)),
            afk_wait: start.afk_mode == Some(true) && start.wait == Some(true),
            target_planning: false,
            new_worktree: asks_new_worktree(start.worktree.as_deref()),
        },
        OpArgs::Conversation(conversation::Args::SendFollowUp(follow)) => OpFacts {
            target_planning: follow
                .agent_session_id
                .parse::<SessionId>()
                .is_ok_and(|target| planning(shared, target)),
            ..OpFacts::default()
        },
        _ => OpFacts::default(),
    }
}

/// Whether `model`, trimmed as the handler trims it, is of the frontier tier
/// and the user hasn't approved it for `workspace` in this run. The approval
/// is checked first, so a fan-out reads the catalogue once. An automation run
/// has nobody to approve, so a cached approval never counts for it: its model
/// is classified by its id and display name alone.
fn frontier_unapproved(
    shared: &Shared,
    origin: &Origin,
    workspace: Option<WorkspaceId>,
    model: &str,
) -> bool {
    let model = model.trim();
    let approved = origin.automation().is_none()
        && workspace.is_some_and(|workspace| {
            lock(&shared.control.policy.frontier).contains(&(workspace, model.to_owned()))
        });
    !approved && is_frontier(model, shared.sessions.model_display_name(model).as_deref())
}

/// Whether `session` is planning now.
fn planning(shared: &Shared, session: SessionId) -> bool {
    if let Some(facts) = shared.agent.modes.facts(session) {
        return facts.modes.plan;
    }
    shared
        .state
        .records()
        .workspaces
        .values()
        .find_map(|entry| entry.workspace.sessions.get(&session))
        .is_some_and(|record| record.modes.plan)
}

/// Whether `worktree` asks for a new one; trimmed, as the selector is.
fn asks_new_worktree(worktree: Option<&str>) -> bool {
    worktree.map(str::trim) == Some(NEW_WORKTREE)
}

#[cfg(test)]
mod tests {
    use super::asks_new_worktree;

    #[test]
    fn a_new_worktree_is_asked_for_however_it_is_padded() {
        assert!(asks_new_worktree(Some("new")));
        assert!(asks_new_worktree(Some(" new ")));
        assert!(!asks_new_worktree(Some("other")));
        assert!(!asks_new_worktree(None));
    }
}
