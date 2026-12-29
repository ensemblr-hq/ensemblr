//! Concierge delivery with a persisted notification fallback (ADR 0252, ADR 0307).
//! Only mailbox-full and persistence failures refund the dispatcher's guardrails.

use std::sync::Arc;

use ensemblr_bridge::ops::{ConciergeMessage, PENDING_MAX, Sender};
use ensemblr_control::args::conversation::{ConciergeReason, MessageConcierge};
use ensemblr_control::bridge::{Outcome, Posted, Refused};
use ensemblr_control::{Code, Envelope, Origin, Reply, Tree};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::ConciergeNotification;
use serde_json::json;

use crate::control::notifications;
use crate::control::ops::conversation;
use crate::shared::Shared;
use crate::state::lock;
use crate::store::StoreError;

/// Posts `args` from `origin` through `shared` and returns the sink that accepted it.
/// Returns a control failure if the sender is unknown, the mailbox is full or persistence fails.
pub(crate) async fn message_concierge(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: MessageConcierge,
) -> Reply {
    let (message, notification) = letter(shared, origin, args)?;
    let noted = told(origin, message.task.as_deref()).and_then(|(root, task)| {
        let turn = conversation::reporting(shared, root, &task)?;
        Some((root, task, turn))
    });
    let sent = send(shared, message, notification).await;
    if let (Err(_), Some((root, task, turn))) = (&sent, &noted) {
        conversation::unreported(shared, *root, task, *turn);
    }
    Ok(json!({ "status": "delivered", "delivered": sent? }))
}

/// The root whose turn a message from `origin` to `task` covers, and that
/// Task; `None` for a message with no Task.
fn told(origin: &Origin, task: Option<&str>) -> Option<(SessionId, String)> {
    match (origin.tree(), task) {
        (Tree::Session(root), Some(task)) => Some((root, task.to_owned())),
        _ => None,
    }
}

/// Posts `message` through `shared`, keeping `notification` for one Concierge
/// doesn't take.
///
/// # Returns
/// The sink, `concierge` or `notification`.
///
/// # Errors
/// A full mailbox, or a notification that couldn't be saved.
async fn send(
    shared: &Arc<Shared>,
    message: ConciergeMessage,
    notification: ConciergeNotification,
) -> Result<&'static str, Envelope> {
    match shared.control.bridge.mailbox.post(message) {
        Ok(mut posted) => {
            let answer = posted.answer().await;
            conclude(shared, posted, answer, notification)
        }
        Err(Refused::NotListening) => {
            notifications::persist(shared, &notification).map(|()| "notification")
        }
        Err(Refused::Full) => return Err(full()),
    }
    .map_err(|error| {
        tracing::error!(%error, "could not persist Concierge notification");
        Envelope::new(
            Code::Internal,
            "Ensemblr could not save the notification. Try again.",
        )
    })
}

/// What `args` from `origin` in `shared` are as a message for Concierge and as
/// the notification that stands in for it, under one id. Returns a control
/// failure when the sender's Workspace isn't recorded.
fn letter(
    shared: &Shared,
    origin: &Origin,
    args: MessageConcierge,
) -> Result<(ConciergeMessage, ConciergeNotification), Envelope> {
    let (workspace, sender) = origin
        .workspace
        .and_then(|workspace| Some((workspace, sender(shared, workspace, origin.session())?)))
        .ok_or_else(|| {
            Envelope::new(
                Code::NotFound,
                "Your workspace isn't recorded, so Concierge couldn't tell who wrote. Put it in \
                 your last message instead.",
            )
        })?;
    let task = super::task_of(shared, origin).map(|by| by.task);
    let id = uuid::Uuid::now_v7().to_string();
    let reason = word(args.reason).to_owned();
    let notification = ConciergeNotification {
        id: id.clone(),
        workspace,
        session: origin.session(),
        reason: reason.clone(),
        message: args.message.clone(),
        task: task.clone(),
    };
    let message = ConciergeMessage {
        id,
        task,
        task_only: false,
        automatic: false,
        reason,
        message: args.message,
        sender,
    };
    Ok((message, notification))
}

/// Ends the wait for `posted`. `answer` is what Concierge said, `None` when the
/// wait ran out. Saves `notification` in `shared` unless the Task took the
/// message; a refused one is saved without its Task.
///
/// It holds the notifications lock, which every acknowledgement takes too: one
/// that arrives now is either taken by the withdrawal or finds the saved row.
///
/// Returns the sink, `concierge` or `notification`, or a store error.
pub(super) fn conclude(
    shared: &Arc<Shared>,
    posted: Posted<'_>,
    answer: Option<Outcome>,
    mut notification: ConciergeNotification,
) -> Result<&'static str, StoreError> {
    let serial = lock(&shared.control.notifications);
    match answer.or_else(|| posted.withdraw()) {
        Some(Outcome::Delivered) => return Ok("concierge"),
        Some(Outcome::Failed(_)) => notification.task = None,
        None => {}
    }
    notifications::persist_held(shared, &serial, &notification)?;
    Ok("notification")
}

/// The refusal of a mailbox that holds all it may.
fn full() -> Envelope {
    Envelope::new(
        Code::DeniedRate,
        format!(
            "Concierge has {PENDING_MAX} messages it hasn't taken yet. Wait a minute and try \
             once more, or put it in your last message."
        ),
    )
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

/// Who wrote from `workspace`, as Concierge shows it: the Workspace and its
/// Project, and `session` with its title for a Session's message. Returns
/// `None` when `shared` has no record of the Workspace or its Project.
pub(super) fn sender(
    shared: &Shared,
    workspace: WorkspaceId,
    session: Option<SessionId>,
) -> Option<Sender> {
    let records = shared.state.records();
    let entry = records.workspaces.get(&workspace)?;
    let workspace = &entry.workspace;
    let project = records.projects.get(&workspace.project)?;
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
