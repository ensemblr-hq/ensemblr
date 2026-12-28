//! What a Concierge Task hears by itself about a root it started or steered
//! (ADR 0306): how each turn ended, and that a turn waits for the user. A turn
//! says nothing when somebody in the root's tree wrote to the Task in it, or
//! while the Task waits for it. Ensemblr posts these into the mailbox agents'
//! messages use, marked `automatic` and `task_only`, and drops its handle: one
//! Concierge doesn't take becomes no notification and spends no budget.

use std::sync::Arc;

use ensemblr_bridge::ops::ConciergeMessage;
use ensemblr_control::fit::{self, BRIEF_REPORT_CHARS};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{SessionId, WorkspaceId};

use super::deliver;
use crate::control::ops::conversation::{self, ClosedTurn};
use crate::shared::Shared;

/// Who wrote, ahead of everything Ensemblr says by itself.
const AUTHOR: &str = "Ensemblr wrote this, not the agent.";

/// How a turn ended, as the Concierge Task behind its root hears it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TurnEnd {
    /// The Harness finished it.
    Finished,
    /// It finished with a plan that waits for the user's review.
    Waiting,
    /// It failed, or the Harness exited during it.
    Failed(TurnFailure),
    /// Somebody stopped, restarted or closed it.
    Stopped,
    /// Nothing to say: the prompt never reached the Harness, or the daemon
    /// let go of the Session.
    Silent,
}

/// A turn's end to tell a Task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Due {
    /// The root's reply target.
    task: String,
    /// The turn's number in the timeline.
    turn: u32,
    /// The exclusive timeline cursor where it ends.
    before: u64,
    /// How it ended.
    end: TurnEnd,
}

/// Decides whether the end `end` of `session`'s turn `closed` is told in
/// `shared`.
///
/// # Returns
/// What to tell. `None` for a silent end, a stopping daemon, a Session no Task
/// started or steered, a turn the Task waits for, a wait the Task was already
/// told of, and any other end of a turn whose tree wrote to the Task.
pub(crate) fn due(
    shared: &Shared,
    session: SessionId,
    closed: &ClosedTurn,
    end: TurnEnd,
) -> Option<Due> {
    if end == TurnEnd::Silent || shared.updates.is_stopping() {
        return None;
    }
    let task = shared.control.bridge.started.of(session)?.task;
    let heard = closed.tasks.contains(&task)
        || match end {
            TurnEnd::Waiting => closed.asked,
            _ => closed.reported.contains(&task),
        };
    (!heard).then_some(Due {
        task,
        turn: closed.turn,
        before: closed.before,
        end,
    })
}

/// Tells the Task behind `session` of `workspace`, when [`due`] says so, how
/// the turn `closed` ended, from a task of `shared`'s: its last message is read
/// by turn number, since the queue may start the next turn first.
pub(crate) fn ended(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: SessionId,
    closed: &ClosedTurn,
    end: TurnEnd,
) {
    let Some(due) = due(shared, session, closed, end) else {
        return;
    };
    let daemon = Arc::clone(shared);
    shared.tasks.spawn(async move {
        let (reason, said) = words(&daemon, session, &due).await;
        post(&daemon, (workspace, session), due.task, reason, &said);
    });
}

/// `session` of `workspace` waits for the user in its running turn: tells the
/// Task behind it once a turn, unless it waits for the turn. `shared` holds
/// both.
pub(crate) fn waiting(shared: &Shared, workspace: WorkspaceId, session: SessionId) {
    if shared.updates.is_stopping() {
        return;
    }
    let Some(by) = shared.control.bridge.started.of(session) else {
        return;
    };
    if conversation::asking(shared, session, &by.task) {
        post(shared, (workspace, session), by.task, "waiting", WAITS);
    }
}

/// What a Task reads of a turn that waits for the user.
const WAITS: &str = "The Session waits for the user, who answers in Ensemblr.";

/// The reason and the sentences for `due`, a turn of `session` in `shared`.
async fn words(shared: &Arc<Shared>, session: SessionId, due: &Due) -> (&'static str, String) {
    match due.end {
        TurnEnd::Finished => {
            let said = finished(shared, session, due).await;
            ("finished", said)
        }
        TurnEnd::Failed(failure) => {
            let detail = conversation::failure_text(shared, session, due.turn, due.before).await;
            ("failed", failed(failure, detail.as_deref()))
        }
        TurnEnd::Waiting => ("waiting", WAITS.to_owned()),
        TurnEnd::Stopped | TurnEnd::Silent => (
            "stopped",
            "The Session was stopped before it reported.".to_owned(),
        ),
    }
}

/// What a Task reads of the finished turn `due` of `session` in `shared`: the
/// start of what it said.
async fn finished(shared: &Arc<Shared>, session: SessionId, due: &Due) -> String {
    const FINISHED: &str = "The Session finished its turn without reporting to you.";
    match conversation::exact_turn(shared, session, Some(due.turn), Some(due.before)).await {
        Ok(said) if said.trim().is_empty() => format!("{FINISHED} It said nothing."),
        Ok(said) => format!(
            "{FINISHED} Its last message starts:\n\n{}",
            fit::head(&said, BRIEF_REPORT_CHARS).text
        ),
        Err(_) => format!("{FINISHED} Ensemblr couldn't read what it said."),
    }
}

/// What a Task reads of a turn that failed with `failure`, `detail` being
/// what the Harness said about it.
fn failed(failure: TurnFailure, detail: Option<&str>) -> String {
    let code = serde_json::to_value(failure)
        .ok()
        .and_then(|value| Some(value.get("code")?.as_str()?.replace('_', " ")))
        .unwrap_or_default();
    let why = detail.map_or_else(String::new, |detail| {
        format!("\n\n{}", fit::head(detail, BRIEF_REPORT_CHARS).text)
    });
    format!("The Session's turn failed: {code}.{why}")
}

/// Posts `said` about `from`, a Workspace and its Session, to `task` for
/// `reason`. A full mailbox and an absent Concierge drop it with a log line.
fn post(
    shared: &Shared,
    (workspace, session): (WorkspaceId, SessionId),
    task: String,
    reason: &str,
    said: &str,
) {
    let Some(sender) = deliver::sender(shared, workspace, Some(session)) else {
        return;
    };
    let message = ConciergeMessage {
        id: uuid::Uuid::now_v7().to_string(),
        task: Some(task),
        task_only: true,
        automatic: true,
        reason: reason.to_owned(),
        message: format!("{AUTHOR} {said}"),
        sender,
    };
    if let Err(refused) = shared.control.bridge.mailbox.post(message) {
        tracing::info!(%session, ?refused, reason, "Concierge didn't take a turn's outcome");
    }
}
