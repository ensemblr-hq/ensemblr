//! The second layer of the decision (ADR 0270): whether what a call names is
//! the caller's to name. Every refusal here is `denied-scope`, and none of
//! them passes with time.

use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_policy::Role;

use super::named;
use crate::args::conversation::{Args as Conversation, StartConversation};
use crate::args::{OpArgs, Touch, id};
use crate::audience::{Seen, SeenProject, SeenSession};
use crate::envelope::{Code, Envelope};
use crate::op::Op;
use crate::origin::{Origin, OriginKind};
use crate::table::Access;

/// A `denied-scope` refusal saying `error`.
fn denied(error: impl Into<String>) -> Envelope {
    Envelope::new(Code::DeniedScope, error)
}

/// Whether what `args` name is `origin`'s to name, as `seen` has it: the
/// options of a spawn, then every Project, the Workspace and every Session,
/// the first refusal winning. [`super::decide`] asks it, and the daemon asks
/// it again from a new look once the user has approved the call.
///
/// # Errors
///
/// `denied-scope`, saying what to do instead.
pub fn reach(origin: &Origin, args: &OpArgs, seen: &Seen) -> Result<(), Envelope> {
    if let OpArgs::Conversation(Conversation::StartConversation(start)) = args {
        spawn_options(origin, start)?;
    }
    for project in &seen.projects {
        linked(origin, project)?;
    }
    let names = args.names();
    let op = args.op();
    if op.def().gate.access != Access::Read
        && let Some(own) = origin.workspace
    {
        if let Some(text) = names.workspace
            && id::<WorkspaceId>(text) != Some(own)
        {
            return Err(denied(format!(
                "{} changes only your own workspace, and `{text}` isn't it. Leave \
                 `workspaceId` out, or say in your report what the other workspace needs.",
                named(op, origin.spelling)
            )));
        }
        if seen.sessions.iter().any(|session| session.workspace != own) {
            return Err(denied(
                "That conversation is in another Workspace: you change only your own Workspace's.",
            ));
        }
    }
    for target in &seen.sessions {
        if names.touch != Touch::Look {
            own_sub_agent(origin, target)?;
        }
        if names.touch == Touch::Wait {
            ends(origin, target, &seen.above)?;
        }
    }
    Ok(())
}

/// Refuses a Project a Concierge Task doesn't link or an automation run
/// doesn't own. A Concierge Task is told the Project's name, and passes one
/// Ensemblr doesn't have so its handler answers `not-found`; an automation
/// run is told nothing about another Project, recorded or not.
///
/// # Errors
///
/// `denied-scope`.
pub fn linked(origin: &Origin, project: &SeenProject) -> Result<(), Envelope> {
    if origin.reaches(project.id) {
        return Ok(());
    }
    if origin.automation().is_some() {
        return Err(denied(
            "That isn't the Project of this automation run, and a run reaches only its own. \
             Leave `projectId` out, or say in the run's output what the other Project needs.",
        ));
    }
    project.name.as_ref().map_or(Ok(()), |name| {
        Err(denied(format!(
            "{name} isn't linked to this Concierge Task. Ask the user to link it in Concierge."
        )))
    })
}

/// Refuses what `origin` may not ask of the conversation `start` opens: a
/// Manager opens only fresh sub-agents, an automation run only a fresh root
/// (another caller's empty tab would carry that caller's modes and lineage),
/// only the Concierge and an automation run state modes, and only the root of
/// a tree picks a worktree.
///
/// # Errors
///
/// `denied-scope`, naming the options to leave out.
fn spawn_options(origin: &Origin, start: &StartConversation) -> Result<(), Envelope> {
    let concierge = matches!(origin.kind, OriginKind::Concierge { .. });
    let automation = origin.automation().is_some();
    let peer = start.peer == Some(true);
    if concierge && peer {
        return Err(denied(format!(
            "{} can't start a peer from the Concierge. Call it without `peer` to start a root \
             conversation instead.",
            named(Op::StartConversation, origin.spelling)
        )));
    }
    if automation && start.chat_tab_id.is_some() {
        return Err(denied(
            "An automation run starts a fresh conversation of its own: leave out `chatTabId`.",
        ));
    }
    let bent = peer
        || start.chat_tab_id.is_some()
        || start.plan_mode.is_some()
        || start.afk_mode.is_some();
    if origin.role() == Role::Manager && bent {
        return Err(denied(
            "As a sub-agent you open only fresh sub-agents of your own: leave out `chatTabId`, \
             `peer`, `planMode` and `afkMode`.",
        ));
    }
    let states_modes = start.plan_mode == Some(true) || start.afk_mode == Some(true);
    if states_modes && !concierge && !automation {
        return Err(denied(
            "`planMode` and `afkMode` are the Concierge's and an automation run's to pass: what you \
             start inherits your own modes. Leave them out.",
        ));
    }
    if origin.lineage.depth > 0 && start.worktree.is_some() {
        return Err(denied(
            "Only the orchestrator at the top of the tree cuts or picks a worktree. Leave out \
             `worktree` and `worktreeName`: what you start opens in your own worktree.",
        ));
    }
    Ok(())
}

/// Refuses a Manager that would steer, close or wait on a Session other than
/// a sub-agent it opened itself.
///
/// # Errors
///
/// `denied-scope`, naming `target`.
fn own_sub_agent(origin: &Origin, target: &SeenSession) -> Result<(), Envelope> {
    match (origin.role(), origin.session()) {
        (Role::Manager, Some(caller)) if !target.lineage.is_child_of(caller) => {
            Err(denied(format!(
                "`{}` isn't one of your own sub-agents: you reach only the leaves you started.",
                target.id
            )))
        }
        _ => Ok(()),
    }
}

/// Refuses a wait on `target` that would never end: on the caller, on a
/// Session `above` it, or, for a sub-agent, on another branch of its tree.
///
/// # Errors
///
/// `denied-scope`, saying why it would never end.
fn ends(origin: &Origin, target: &SeenSession, above: &[SessionId]) -> Result<(), Envelope> {
    let Some(caller) = origin.session() else {
        return Ok(());
    };
    let root = |above: &[SessionId], own| above.last().copied().unwrap_or(own);
    let why = if target.id == caller {
        "it is you"
    } else if above.contains(&target.id) {
        "it is waiting on you"
    } else if origin.role() != Role::Root
        && root(above, caller) == root(&target.above, target.id)
        && !target.above.contains(&caller)
    {
        "it sits on another branch of your tree"
    } else {
        return Ok(());
    };
    Err(denied(format!(
        "You can't wait on `{}`: {why}, so the wait would never end. Wait on your own sub-agents \
         instead.",
        target.id
    )))
}
