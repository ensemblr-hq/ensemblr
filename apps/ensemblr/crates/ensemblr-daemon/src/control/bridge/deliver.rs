//! Concierge delivery with a persisted notification fallback (ADR 0252).
//! Only mailbox-full and persistence failures refund the dispatcher's guardrails.

use std::sync::Arc;

use ensemblr_bridge::ops::{PENDING_MAX, Sender};
use ensemblr_control::args::conversation::{ConciergeReason, MessageConcierge};
use ensemblr_control::bridge::{Outcome, Refused};
use ensemblr_control::{Code, Envelope, Origin, Reply};
use serde_json::json;

use crate::shared::Shared;

/// Posts `args` from `origin` through `shared` and returns the sink that accepted it.
/// Returns a control failure if the sender is unknown, the mailbox is full or persistence fails.
pub(crate) async fn message_concierge(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: MessageConcierge,
) -> Reply {
    let (workspace, sender) = sender(shared, origin).ok_or_else(|| {
        Envelope::new(
            Code::NotFound,
            "Your workspace isn't recorded, so Concierge couldn't tell who wrote. Put it in your \
             last message instead.",
        )
    })?;
    let notification = ensemblr_protocol::ConciergeNotification {
        id: uuid::Uuid::now_v7().to_string(),
        workspace,
        session: origin.session(),
        reason: word(args.reason).to_owned(),
        message: args.message.clone(),
    };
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
        Ok(Outcome::Delivered) => Ok(json!({ "status": "delivered", "delivered": "concierge" })),
        Ok(Outcome::Failed(_)) | Err(Refused::NotListening) => {
            super::super::notifications::persist(shared, &notification).map_err(|error| {
                tracing::error!(%error, "could not persist Concierge notification");
                Envelope::new(
                    Code::Internal,
                    "Ensemblr could not save the notification. Try again.",
                )
            })?;
            Ok(json!({ "status": "delivered", "delivered": "notification" }))
        }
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
/// its Session for a Session's token. Returns the resolved Workspace id alongside
/// the Bridge sender, or `None` when `shared` has no record for `origin`.
fn sender(shared: &Shared, origin: &Origin) -> Option<(ensemblr_core::WorkspaceId, Sender)> {
    let records = shared.state.records();
    let entry = records.workspaces.get(&origin.workspace?)?;
    let workspace = &entry.workspace;
    let project = records.projects.get(&workspace.project)?;
    let session = origin.session();
    let title = session
        .and_then(|session| workspace.sessions.get(&session))
        .and_then(|record| record.name.clone());
    Some((
        workspace.id,
        Sender {
            workspace_id: workspace.id.to_string(),
            workspace_name: workspace.name.to_string(),
            project_id: workspace.project.to_string(),
            project_name: project.project.name.as_str().to_owned(),
            session_id: session.map(|session| session.to_string()),
            session_title: title,
        },
    ))
}
