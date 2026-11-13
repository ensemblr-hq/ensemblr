//! `message_concierge` (ADR 0124): an agent's message to the Concierge
//! daemon, posted to the mailbox with its sender read from its token's
//! origin, never from its arguments, and with the Concierge Task that
//! started its tree, if one did. With nobody listening the call is
//! `not-found` and keeps nothing; otherwise it answers once Concierge
//! acknowledges the message, or fails after the wait for that runs out.
//! The guardrails (10 a Session, 3 a minute) are the dispatcher's: a
//! refusal here refunds them, a failed delivery keeps them.

use ensemblr_bridge::ops::{PENDING_MAX, Sender};
use ensemblr_control::args::conversation::{ConciergeReason, MessageConcierge};
use ensemblr_control::bridge::{Outcome, Refused};
use ensemblr_control::{Code, Envelope, Origin, Reply};
use serde_json::json;

use crate::shared::Shared;

/// What a caller is told when no Concierge listens.
const NOBODY: &str =
    "No Concierge is listening, so nobody would read this. Put it in your last message instead.";

/// Whether a Concierge is listening now.
pub(crate) fn listening(shared: &Shared) -> bool {
    shared.control.bridge.mailbox.listening()
}

/// The `not-found` a caller gets when no Concierge listens.
pub(crate) fn nobody() -> Envelope {
    Envelope::new(Code::NotFound, NOBODY)
}

/// Posts `args` from `origin` and waits for what became of it.
pub(crate) async fn message_concierge(
    shared: &Shared,
    origin: &Origin,
    args: MessageConcierge,
) -> Reply {
    let sender = sender(shared, origin).ok_or_else(|| {
        Envelope::new(
            Code::NotFound,
            "Your workspace isn't recorded, so Concierge couldn't tell who wrote. Put it in your \
             last message instead.",
        )
    })?;
    let posted = shared
        .control
        .bridge
        .mailbox
        .deliver(
            super::task_of(shared, origin).map(|by| by.task),
            word(args.reason).to_owned(),
            args.message,
            sender,
        )
        .await;
    match posted {
        Ok(Outcome::Delivered) => Ok(json!({ "status": "delivered" })),
        Ok(Outcome::Failed(reason)) => Ok(json!({ "status": "failed", "reason": reason })),
        Err(Refused::NotListening) => Err(nobody()),
        Err(Refused::Full) => Err(Envelope::new(
            Code::DeniedRate,
            format!(
                "Concierge has {PENDING_MAX} messages it hasn't taken yet. Wait a minute and try \
                 once more, or put it in your last message."
            ),
        )),
    }
}

/// `reason` as the wire spells it.
const fn word(reason: ConciergeReason) -> &'static str {
    match reason {
        ConciergeReason::NeedDecision => "need_decision",
        ConciergeReason::Blocked => "blocked",
        ConciergeReason::BriefWrong => "brief_wrong",
        ConciergeReason::Progress => "progress",
        ConciergeReason::Done => "done",
    }
}

/// Who `origin` is, as Concierge shows it: its Workspace and Project, and
/// its Session for a Session's token. `None` when they aren't recorded.
fn sender(shared: &Shared, origin: &Origin) -> Option<Sender> {
    let records = shared.state.records();
    let entry = records.workspaces.get(&origin.workspace?)?;
    let workspace = &entry.workspace;
    let project = records.projects.get(&workspace.project)?;
    let session = origin.session();
    let title = session
        .and_then(|session| workspace.sessions.get(&session))
        .and_then(|record| record.name.clone());
    Some(Sender {
        workspace_id: workspace.id.to_string(),
        workspace_name: workspace.name.to_string(),
        project_id: workspace.project.to_string(),
        project_name: project.project.name.as_str().to_owned(),
        session_id: session.map(|session| session.to_string()),
        session_title: title,
    })
}
