//! The Concierge's reach (phase 13's linked Projects): a Concierge Task
//! token reaches only the Ensemblr Projects its Task links, and an
//! automation run's token only its own Project (ADR 0251). Before a
//! handler runs, [`check`] finds the Project of every Workspace,
//! conversation, chat tab or Project a call names and refuses one outside
//! them with `denied-scope`; a terminal's is checked where its id is
//! resolved ([`within`]), and the lists keep only what [`reaches`]. An id
//! that names nothing passes, so its handler answers `not-found`. Every
//! other caller is bound by the Workspace scope alone.

use ensemblr_control::args::{conversation, workspace};
use ensemblr_control::envelope::Code;
use ensemblr_control::{Envelope, OpArgs, Origin};
use ensemblr_core::{ProjectId, SessionId, WorkspaceId};

use super::scope;
use crate::shared::Shared;

/// Whether `origin` reaches `project`: always, but for a Concierge Task
/// token whose Task doesn't link it and an automation run's token of
/// another Project.
pub(crate) fn reaches(origin: &Origin, project: ProjectId) -> bool {
    origin
        .linked()
        .is_none_or(|linked| linked.contains(&project))
}

/// Refuses a call whose ids reach a Project outside the caller's linked
/// ones.
///
/// # Errors
///
/// `denied-scope`, naming the way out.
pub(super) fn check(shared: &Shared, origin: &Origin, args: &OpArgs) -> Result<(), Envelope> {
    if origin.linked().is_none() {
        return Ok(());
    }
    if let Some(project) = named_project(args) {
        return project_within(shared, origin, project);
    }
    let workspaces = scope::named(args)
        .and_then(scope::parse_workspace)
        .into_iter()
        .chain(sessions(args).filter_map(|session| home(shared, session)));
    for workspace in workspaces {
        within(shared, origin, workspace)?;
    }
    Ok(())
}

/// Refuses `workspace` when its Project is outside `origin`'s linked ones;
/// a Workspace the daemon doesn't know passes.
///
/// # Errors
///
/// `denied-scope`, naming the Project.
pub(crate) fn within(
    shared: &Shared,
    origin: &Origin,
    workspace: WorkspaceId,
) -> Result<(), Envelope> {
    let project = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.project);
    project.map_or(Ok(()), |project| project_within(shared, origin, project))
}

/// Passes when `origin` reaches `project`, and else refuses with
/// `denied-scope`. The message names no Project of the caller's outside
/// reach, so the refusal tells nothing about it.
///
/// # Errors
///
/// `denied-scope`.
fn project_within(shared: &Shared, origin: &Origin, project: ProjectId) -> Result<(), Envelope> {
    if reaches(origin, project) {
        return Ok(());
    }
    if origin.automation().is_some() {
        return Err(Envelope::new(
            Code::DeniedScope,
            "That isn't the Project of this automation run, and a run reaches only its own. \
             Leave `projectId` out, or say in the run's output what the other Project needs.",
        ));
    }
    let records = shared.state.records();
    let Some(entry) = records.projects.get(&project) else {
        return Ok(());
    };
    let name = entry.project.name.as_str();
    Err(Envelope::new(
        Code::DeniedScope,
        format!(
            "{name} isn't linked to this Concierge Task. Ask the user to link it in Concierge."
        ),
    ))
}

/// The Project `create_workspace` names, if it parses.
fn named_project(args: &OpArgs) -> Option<ProjectId> {
    match args {
        OpArgs::Workspace(workspace::Args::CreateWorkspace(args)) => {
            args.project_id.as_deref()?.trim().parse().ok()
        }
        _ => None,
    }
}

/// The conversations and chat tabs (a tab's id is its Session's) `args`
/// name, those that parse.
fn sessions(args: &OpArgs) -> impl Iterator<Item = SessionId> + '_ {
    use conversation::Args as C;
    let named: Vec<&str> = match args {
        OpArgs::Conversation(C::StartConversation(args)) => {
            args.chat_tab_id.as_deref().into_iter().collect()
        }
        OpArgs::Conversation(C::SendFollowUp(args)) => vec![args.agent_session_id.as_str()],
        OpArgs::Conversation(C::WaitForAgents(args)) => {
            args.targets.iter().flatten().map(String::as_str).collect()
        }
        OpArgs::Conversation(C::CloseTab(args)) => vec![args.chat_tab_id.as_str()],
        OpArgs::Conversation(C::GetConversationStatus(args)) => {
            args.agent_session_id.as_deref().into_iter().collect()
        }
        OpArgs::Conversation(C::GetLastMessage(args)) => vec![args.agent_session_id.as_str()],
        OpArgs::Conversation(C::ReadConversation(args)) => vec![args.agent_session_id.as_str()],
        OpArgs::Workspace(workspace::Args::FocusTab(args)) => vec![args.chat_tab_id.as_str()],
        _ => Vec::new(),
    };
    named
        .into_iter()
        .filter_map(|text| text.trim().parse::<SessionId>().ok())
}

/// `session`'s Workspace, if it is recorded.
pub(super) fn home(shared: &Shared, session: SessionId) -> Option<WorkspaceId> {
    crate::sessions::recorded(shared, session)
        .ok()
        .map(|(workspace, _)| workspace)
}
