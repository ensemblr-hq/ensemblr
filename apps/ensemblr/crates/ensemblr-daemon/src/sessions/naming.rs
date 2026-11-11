//! Naming from the first message (spec 11, plan §3.13): a Session's chat
//! tab takes the first line of its first message at once, on every Harness
//! alike (no Harness's own title request, phase 6 Q10), until the Text
//! generation model's title replaces it (`titles`, ADR 0147); and the
//! first message of a Workspace names the Workspace provisionally, once,
//! as phase 4's `ProposeName` does, then its title names it again
//! (ADR 0152).

use std::sync::Arc;

use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::{SessionId, WorkspaceId, naming};

use crate::shared::Shared;
use crate::workspaces;

/// `session` of `workspace` was sent `text`, the message in the user's
/// own words, its attachments' names left out: if it has no name, it takes
/// one from it, and if it is the Workspace's first message, the Workspace
/// is named from it too, in the background, so the send doesn't wait for
/// git.
pub(super) fn first_message(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: SessionId,
    text: &str,
) {
    let (unnamed, first, nameable) = {
        let records = shared.state.records();
        let Some(entry) = records.workspaces.get(&workspace) else {
            return;
        };
        let sessions = &entry.workspace.sessions;
        let unnamed = sessions
            .get(&session)
            .is_some_and(|record| record.name.is_none());
        let first = sessions.values().all(|record| record.name.is_none());
        (
            unnamed,
            first,
            naming::may_name_provisionally(&entry.workspace),
        )
    };
    if !unnamed {
        return;
    }
    let Some(name) = naming::tab_title(text) else {
        return;
    };
    if !apply(shared, workspace, session, &name) {
        return;
    }
    // A slash command is no subject to title.
    if !text.trim_start().starts_with('/') {
        super::titles::generate(shared, workspace, session, text, name, first && nameable);
    }
    if first && nameable {
        let naming = Arc::clone(shared);
        let prompt = text.to_owned();
        let task = tokio::spawn(async move {
            if let Err(failure) = workspaces::propose_name(&naming, workspace, &prompt).await {
                tracing::warn!(%workspace, ?failure, "couldn't name a Workspace from its first message");
            }
        });
        shared.state.keep_task(task.abort_handle());
    }
}

/// Names `session` `name`: records it, and tells the control layer and
/// the Session's feed. Whether it was recorded.
fn apply(shared: &Shared, workspace: WorkspaceId, session: SessionId, name: &str) -> bool {
    let event = WorkspaceEvent::SessionRenamed {
        session,
        name: name.to_owned(),
    };
    if let Err(failure) = workspaces::record(shared, workspace, &event, |_| Ok(())) {
        tracing::warn!(%session, ?failure, "couldn't name a Session");
        return false;
    }
    // Not the user's choice, so an agent's `set_name` may replace it.
    crate::control::ops::conversation::named(shared, session, name);
    if let Some(feed) = shared.live.hub.session(session) {
        let name = name.to_owned();
        feed.update_summary(&shared.live.hub, |summary| summary.name = Some(name));
    }
    true
}

/// Names `session` `name`, a generated title, if it is still called
/// `provisional`: a user's or an agent's name since then stays.
pub(super) fn rename_if(
    shared: &Shared,
    workspace: WorkspaceId,
    session: SessionId,
    provisional: &str,
    name: &str,
) {
    let current = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .and_then(|entry| entry.workspace.sessions.get(&session))
        .and_then(|record| record.name.clone());
    if current.as_deref() == Some(provisional) && name != provisional {
        apply(shared, workspace, session, name);
    }
}
