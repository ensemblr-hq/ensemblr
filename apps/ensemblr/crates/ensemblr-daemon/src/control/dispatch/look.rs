//! What the records and the live modes say about one call (ADR 0270): the
//! [`Seen`] that `policy::decide` answers from. Everything the call names is
//! read under one records lock.
//!
//! The live modes are a second source, read just before the records, so this
//! is one look, not one transaction. No `agent.modes`, bridge or frontier
//! lock is taken inside the records lock.

use ensemblr_control::args::{conversation, id};
use ensemblr_control::frontier::is_frontier;
use ensemblr_control::{
    Code, Envelope, Moment, OpArgs, Origin, OriginKind, Seen, SeenProject, SeenSession,
};
use ensemblr_core::control::MAX_DEPTH;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{ProjectId, SessionId, WorkspaceId};

use crate::shared::Shared;
use crate::state::{Records, lock};

/// Looks up everything `args`, from `origin`, name in `shared`'s records.
/// What isn't recorded is left out, so its handler answers `not-found`.
///
/// The call acts in the caller's own Workspace, else the one it names, else
/// that of the first Session it names, so a Concierge Task's follow-up meets
/// the Permission mode of its target.
///
/// # Errors
///
/// `internal` when the caller's own Session or Workspace isn't recorded:
/// fails closed.
pub(super) fn look(shared: &Shared, origin: &Origin, args: &OpArgs) -> Result<Seen, Envelope> {
    let names = args.names();
    let named_workspace = names.workspace.and_then(id::<WorkspaceId>);
    let named_project = names.project.and_then(id::<ProjectId>);
    let live = |session| shared.agent.modes.facts(session).map(|facts| facts.modes);
    let own_modes = origin.session().and_then(live);
    let targets: Vec<(SessionId, Option<SessionModes>)> = names
        .sessions
        .iter()
        .filter_map(|text| id(text))
        .map(|target| (target, live(target)))
        .collect();

    let records = shared.state.records();
    let sessions: Vec<SeenSession> = targets
        .into_iter()
        .filter_map(|(target, live)| {
            let (entry, record) = records.session(target)?;
            Some(SeenSession {
                id: target,
                workspace: entry.workspace.id,
                lineage: record.lineage,
                planning: live.unwrap_or(record.modes).plan,
                above: above(&records, target),
            })
        })
        .collect();
    let workspace = origin
        .workspace
        .or(named_workspace)
        .or_else(|| sessions.first().map(|session| session.workspace));
    let moment = moment(shared, &records, origin, workspace, own_modes)
        .ok_or_else(|| Envelope::new(Code::Internal, ensemblr_policy::reason::UNREACHABLE))?;
    let projects = named_project
        .map(|project| seen_project(&records, project))
        .into_iter()
        .chain(named_workspace.and_then(|named| project(&records, named)))
        .chain(
            sessions
                .iter()
                .filter_map(|session| project(&records, session.workspace)),
        )
        .collect();
    let above = origin
        .session()
        .map_or_else(Vec::new, |caller| above(&records, caller));
    drop(records);

    let frontier = match args {
        OpArgs::Conversation(conversation::Args::StartConversation(start)) => start
            .model
            .as_deref()
            .is_some_and(|model| frontier_unapproved(shared, origin, workspace, model)),
        _ => false,
    };
    Ok(Seen {
        workspace,
        moment,
        concierge_tree: crate::control::bridge::task_of(shared, origin).is_some(),
        frontier,
        projects,
        sessions,
        above,
    })
}

/// The Project of `workspace` in `records`; `None` for a Workspace they don't
/// hold.
pub(crate) fn project(records: &Records, workspace: WorkspaceId) -> Option<SeenProject> {
    let entry = records.workspaces.get(&workspace)?;
    Some(seen_project(records, entry.workspace.project))
}

/// `project` with the name `records` give it, if they hold it.
fn seen_project(records: &Records, project: ProjectId) -> SeenProject {
    SeenProject {
        id: project,
        name: records
            .projects
            .get(&project)
            .map(|entry| entry.project.name.as_str().to_owned()),
    }
}

/// The Sessions above `session` in `records`, its parent first.
pub(crate) fn above(records: &Records, session: SessionId) -> Vec<SessionId> {
    let parent_of = |id| {
        records
            .session(id)
            .and_then(|(_, record)| record.lineage.parent)
    };
    let mut found = Vec::new();
    let mut at = session;
    // A tree is at most MAX_DEPTH deep, and a peer's chain a few more; the
    // cap keeps a corrupt cycle from looping.
    for _ in 0..usize::from(MAX_DEPTH) * 4 {
        let Some(parent) = parent_of(at) else { break };
        if found.contains(&parent) || parent == session {
            break;
        }
        found.push(parent);
        at = parent;
    }
    found
}

/// `origin`'s moment, acting in `workspace`: its Session's Plan Mode and AFK
/// (`live`, else as recorded) and the Workspace's Permission mode as it is
/// now. `None` when its own Session or Workspace isn't in `records`.
///
/// An automation run has nobody to confirm anything, so AFK is on for it: a
/// control write is approved at the dispatch boundary, and a peer or a
/// frontier model is refused (ADR 0251). The Concierge has no modes of its
/// own (it states them per spawn) and acts in the Workspace it names; a write
/// with none yet, such as `create_workspace`, uses the app default.
fn moment(
    shared: &Shared,
    records: &Records,
    origin: &Origin,
    workspace: Option<WorkspaceId>,
    live: Option<SessionModes>,
) -> Option<Moment> {
    let mode = |workspace: WorkspaceId| {
        records
            .workspaces
            .get(&workspace)
            .map(|entry| crate::sessions::mode_of(shared, records, entry))
    };
    let (modes, mode) = match origin.kind {
        OriginKind::Session { session, .. } => {
            let entry = records.workspaces.get(&origin.workspace?)?;
            let recorded = entry.workspace.sessions.get(&session)?.modes;
            (live.unwrap_or(recorded), mode(entry.workspace.id)?)
        }
        OriginKind::Terminal { .. } => (SessionModes::OFF, mode(origin.workspace?)?),
        OriginKind::Concierge { .. } | OriginKind::Bridge | OriginKind::Automation { .. } => (
            SessionModes {
                plan: false,
                afk: origin.automation().is_some(),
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

/// Whether AFK is on for `origin` in `shared`, as [`look`] sees it, for a
/// handler that must judge a command `decide` can't read whole. On when the
/// caller's Session or Workspace is no longer recorded: fails closed.
pub(crate) fn afk(shared: &Shared, origin: &Origin) -> bool {
    let live = origin
        .session()
        .and_then(|session| shared.agent.modes.facts(session))
        .map(|facts| facts.modes);
    let records = shared.state.records();
    moment(shared, &records, origin, origin.workspace, live).is_none_or(|moment| moment.afk)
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
