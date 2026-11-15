//! Branch from here, from the press to the branch's tab (spec 6): the
//! press spins the prompt's icon and opens the branch's tab in front at
//! once, saying "Branching…", under an id the app picks and sends with the
//! request; the tab becomes the branch's when its summary lands. A second
//! press while one is on its way makes none. A refusal closes the tab and
//! says why under the prompt, with Try again.

use ensemblr_client::{ClientError, SessionSummary};
use ensemblr_core::SessionId;
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::timeline::BranchState;
use gpui::{AnyWindowHandle, App, Entity};

use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::failures;

/// Where a branch's answer goes back to.
pub(crate) struct Asked {
    app: Entity<AppState>,
    timeline: Entity<SessionTimeline>,
    from: SessionId,
    at: TimelineSeq,
    workspace: ensemblr_core::WorkspaceId,
    draft: u32,
    /// The id the app gave the branch.
    pub(crate) id: SessionId,
}

/// Asks for a Session branch of `timeline`'s Session at its prompt `at`.
pub(crate) fn start(
    app: &Entity<AppState>,
    timeline: &Entity<SessionTimeline>,
    at: TimelineSeq,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let read = app.read(cx);
    let session = timeline.read(cx).session();
    let (Some(client), Some(io)) = (read.client_of_session(session).cloned(), read.io().cloned())
    else {
        crate::state::toast::error(window, failures::of(&ClientError::Disconnected), cx);
        return;
    };
    let Some(asked) = begin(app, timeline, at, cx) else {
        return;
    };
    let (from, id) = (asked.from, asked.id);
    let running = io.run(async move { client.branch_session_as(from, at, id).await });
    cx.spawn(async move |cx| {
        let answer = running.await.unwrap_or(Err(ClientError::Disconnected));
        cx.update(|cx| answered(&asked, answer, cx));
    })
    .detach();
}

/// Shows the branch of `timeline`'s Session at `at` on its way, at once:
/// the prompt's icon spins and the branch's tab opens in front. `None`
/// while another branch from it is on its way, or for a Session the app
/// doesn't know.
pub(crate) fn begin(
    app: &Entity<AppState>,
    timeline: &Entity<SessionTimeline>,
    at: TimelineSeq,
    cx: &mut App,
) -> Option<Asked> {
    if timeline.read(cx).branching() {
        return None;
    }
    let from = timeline.read(cx).session();
    let workspace = app.read(cx).store().sessions.get(&from)?.workspace;
    let id = SessionId::from_uuid(uuid::Uuid::now_v7());
    let draft = crate::state::chat::tabs::next_draft();
    app.update(cx, |app, cx| {
        app.chat_mut().branching(workspace, draft, id);
        cx.notify();
    });
    timeline.update(cx, |timeline, cx| {
        timeline.set_branch(at, BranchState::Pending, cx);
    });
    Some(Asked {
        app: app.clone(),
        timeline: timeline.clone(),
        from,
        at,
        workspace,
        draft,
        id,
    })
}

/// The daemon's answer to `asked`, in its tab and under its prompt.
pub(crate) fn answered(asked: &Asked, answer: Result<SessionSummary, ClientError>, cx: &mut App) {
    let state = match answer {
        Ok(_) => {
            asked.app.update(cx, |app, cx| {
                app.chat_mut().branch_opened(asked.workspace, asked.draft);
                cx.notify();
            });
            BranchState::Idle
        }
        Err(error) => {
            tracing::warn!(%error, "the daemon refused to branch");
            asked.app.update(cx, |app, cx| {
                app.chat_mut()
                    .branch_refused(asked.workspace, asked.draft, asked.id, asked.from);
                cx.notify();
            });
            BranchState::Failed(failures::of(&error).into())
        }
    };
    asked
        .timeline
        .update(cx, |timeline, cx| timeline.set_branch(asked.at, state, cx));
}

#[cfg(test)]
mod tests;
