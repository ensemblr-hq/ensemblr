//! Which requests change a Workspace, so its lease decides them first
//! (departure 5): a message, a new Session, a terminal or script, a
//! checkpoint restore, an archive or a restore. Everything else passes
//! after one `match`, with no lock taken.

use ensemblr_core::message::Message;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{AgentRequest, Request, TerminalRequest};

use crate::shared::Shared;

/// A request that changes a Workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Change {
    /// The Workspace.
    pub(crate) workspace: WorkspaceId,
    /// What it is.
    pub(crate) kind: Kind,
}

/// What a [`Change`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A message to a Session: it waits for the lease if another Machine
    /// holds it.
    Message {
        /// The Session.
        session: SessionId,
        /// The message.
        message: Message,
    },
    /// Anything else, which is refused if another Machine holds it.
    Other,
}

/// What `request` changes, before any lock: a Workspace, or a Session's.
#[derive(Debug, PartialEq, Eq)]
enum Target<'a> {
    Workspace(WorkspaceId),
    Session(SessionId, &'a Message),
}

/// The change `request` makes, if it makes one.
pub(crate) fn of(shared: &Shared, request: &Request) -> Option<Change> {
    match target(request)? {
        Target::Workspace(workspace) => Some(Change {
            workspace,
            kind: Kind::Other,
        }),
        Target::Session(session, message) => Some(Change {
            workspace: workspace_of(shared, session)?,
            kind: Kind::Message {
                session,
                message: message.clone(),
            },
        }),
    }
}

/// What `request` is about, if it changes a Workspace.
fn target(request: &Request) -> Option<Target<'_>> {
    match request {
        Request::SendMessage {
            session, message, ..
        } => Some(Target::Session(*session, message)),
        Request::StartSession(new) => Some(Target::Workspace(new.workspace)),
        Request::Terminal(TerminalRequest::Start { workspace, .. })
        | Request::Agent(AgentRequest::RestoreCheckpoint { workspace, .. })
        | Request::ArchiveWorkspace { workspace }
        | Request::RestoreWorkspace { workspace }
        | Request::ContinueWorkspace { workspace } => Some(Target::Workspace(*workspace)),
        _ => None,
    }
}

/// The Workspace `session` is in.
fn workspace_of(shared: &Shared, session: SessionId) -> Option<WorkspaceId> {
    shared
        .state
        .records()
        .workspaces
        .values()
        .find(|entry| entry.workspace.sessions.contains_key(&session))
        .map(|entry| entry.workspace.id)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::message::Message;
    use ensemblr_core::{SessionId, WorkspaceId};
    use ensemblr_protocol::{AgentRequest, Request, TerminalRequest};

    use super::{Target, target};

    fn workspace() -> WorkspaceId {
        WorkspaceId::from_uuid(uuid::Uuid::from_u128(7))
    }

    #[test]
    fn a_change_to_a_workspace_is_guarded_and_a_read_is_not() {
        let workspace = workspace();
        let changes = [
            Request::ArchiveWorkspace { workspace },
            Request::RestoreWorkspace { workspace },
            Request::Terminal(TerminalRequest::Start {
                workspace,
                start: ensemblr_protocol::StartTerminal::Shell,
            }),
            Request::Agent(AgentRequest::RestoreCheckpoint {
                workspace,
                turn: "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap(),
                branch: false,
            }),
        ];
        for request in &changes {
            assert_eq!(
                target(request),
                Some(Target::Workspace(workspace)),
                "{request:?}"
            );
        }
        let reads = [
            Request::ListProjects,
            Request::Terminal(TerminalRequest::List { workspace }),
            Request::SetPinned {
                workspace,
                pinned: true,
            },
        ];
        for request in &reads {
            assert_eq!(target(request), None, "{request:?}");
        }
    }

    #[test]
    fn a_message_is_guarded_through_its_session() {
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(9));
        let message = Message {
            text: "carry on".to_owned(),
            tokens: Vec::new(),
            tray: Vec::new(),
        };
        let request = Request::SendMessage {
            prompt_id: None,
            session,
            message: message.clone(),
            how: ensemblr_core::followup::SendHow::Auto,
        };
        assert_eq!(target(&request), Some(Target::Session(session, &message)));
    }
}
